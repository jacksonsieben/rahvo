//! Encryption of what opens a connection: bank session data (spec 02, "Session
//! data") and Trading 212 keys (spec 08, "Credentials").
//!
//! Each value is encrypted with AES-256-GCM under the **data key**, with a new
//! random nonce, and bound to its [`Place`] (table, column and row), so a value
//! copied elsewhere does not open. The data key is in the `data_key` table,
//! encrypted under the **master key**, which is only in a file the operator
//! gives the server (`RAHVO_SECRET_KEY_FILE`).
//!
//! The data key is read from the database for each value rather than kept in
//! memory, so a rotation from another process (`rahvo-api rotate-data-key`) is
//! safe while the server runs.

use std::fmt;

use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey},
    rand,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sqlx::{Connection, PgConnection};
use uuid::Uuid;

const KEY_LEN: usize = 32;
const TAG_LEN: usize = 16;
/// The first byte of every encrypted value: how it is laid out.
const VERSION: u8 = 1;
/// Version, key id and nonce, before the encrypted bytes.
const HEADER_LEN: usize = 1 + 16 + NONCE_LEN;

/// Every column that holds encrypted values, for the rotation. `tests/vault.rs`
/// fails when a column named `…_sealed` is missing here.
pub const SEALED_COLUMNS: &[SealedColumn] = &[
    CONNECTION_SESSION,
    CONNECTION_CREDENTIALS,
    ACCOUNT_UID,
    EDENRED_REMEMBER_TOKEN,
    EDENRED_PIN,
];

/// A connection's Enable Banking session id.
pub const CONNECTION_SESSION: SealedColumn = SealedColumn {
    table: "connections",
    column: "session_sealed",
};

/// A connection's Trading 212 key and secret.
pub const CONNECTION_CREDENTIALS: SealedColumn = SealedColumn {
    table: "connections",
    column: "credentials_sealed",
};

/// An account's id in its connection's current session (`uid`).
pub const ACCOUNT_UID: SealedColumn = SealedColumn {
    table: "accounts",
    column: "uid_sealed",
};

/// An Edenred connection's `rememberMeToken`, which signs it in with the PIN.
pub const EDENRED_REMEMBER_TOKEN: SealedColumn = SealedColumn {
    table: "edenred_connections",
    column: "remember_token_sealed",
};

/// An Edenred connection's PIN.
pub const EDENRED_PIN: SealedColumn = SealedColumn {
    table: "edenred_connections",
    column: "pin_sealed",
};

/// A `bytea` column of encrypted values, in a table whose key is `id uuid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SealedColumn {
    pub table: &'static str,
    pub column: &'static str,
}

impl SealedColumn {
    pub fn of(self, id: Uuid) -> Place {
        Place { column: self, id }
    }
}

/// Where an encrypted value is kept; it opens nowhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub column: SealedColumn,
    pub id: Uuid,
}

#[derive(Debug)]
pub enum VaultError {
    Database(sqlx::Error),
    /// The master key is not the one the data key was encrypted with.
    WrongMasterKey,
    /// The database has no data key: [`Vault::prepare`] has not run.
    NoDataKey,
    /// Encrypted under a data key that is gone. After a rotation that just
    /// ended, reading the value again gives the new one; after
    /// `forget-data-key`, it is lost and the bank has to be connected again.
    UnknownDataKey,
    /// Damaged, or not from this place.
    Damaged,
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(f, "database error: {error}"),
            Self::WrongMasterKey => f.write_str(
                "RAHVO_SECRET_KEY_FILE is not the key this database was set up with. \
                 Put the right key back. If it is lost, run `rahvo-api forget-data-key`: \
                 every bank has to be connected again, and no transaction is lost",
            ),
            Self::NoDataKey => f.write_str("the database has no data key"),
            Self::UnknownDataKey => f.write_str("encrypted with a data key that is gone"),
            Self::Damaged => f.write_str("an encrypted value is damaged or was moved"),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<sqlx::Error> for VaultError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// The key that encrypts the data key, kept out of `{:?}`.
#[derive(Clone, PartialEq, Eq)]
pub struct MasterKey([u8; KEY_LEN]);

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey(…)")
    }
}

impl MasterKey {
    /// 32 random bytes in base64, as `openssl rand -base64 32` writes them. The
    /// error never has the key.
    pub fn parse(text: &str) -> Result<Self, String> {
        STANDARD
            .decode(text.trim())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .map(Self)
            .ok_or_else(|| {
                "not 32 bytes in base64; make one with `openssl rand -base64 32`".to_owned()
            })
    }

    fn wrap(&self, key: &DataKey) -> Vec<u8> {
        encrypt(&self.0, &wrapping(key.id), &key.key)
    }

    fn unwrap(&self, id: Uuid, wrapped: &[u8]) -> Result<DataKey, VaultError> {
        let key = decrypt(&self.0, &wrapping(id), wrapped)
            .and_then(|key| key.try_into().ok())
            .ok_or(VaultError::WrongMasterKey)?;
        Ok(DataKey { id, key })
    }
}

/// What an encrypted data key is bound to.
fn wrapping(id: Uuid) -> Vec<u8> {
    [b"rahvo data key\0".as_slice(), id.as_bytes()].concat()
}

/// The key that encrypts the values.
struct DataKey {
    id: Uuid,
    key: [u8; KEY_LEN],
}

impl DataKey {
    fn generate() -> Self {
        Self {
            id: uuid::Builder::from_random_bytes(random()).into_uuid(),
            key: random(),
        }
    }

    fn seal(&self, place: Place, value: &[u8]) -> Vec<u8> {
        let mut sealed = vec![VERSION];
        sealed.extend(self.id.as_bytes());
        sealed.extend(encrypt(&self.key, &self.binding(place), value));
        sealed
    }

    fn open(&self, place: Place, sealed: &[u8]) -> Result<Vec<u8>, VaultError> {
        if sealed.len() < HEADER_LEN + TAG_LEN || sealed[0] != VERSION {
            return Err(VaultError::Damaged);
        }
        let (id, encrypted) = sealed[1..].split_at(16);
        if id != self.id.as_bytes() {
            return Err(VaultError::UnknownDataKey);
        }
        decrypt(&self.key, &self.binding(place), encrypted).ok_or(VaultError::Damaged)
    }

    /// Names can't have a NUL and ids have one length, so no two places share this.
    fn binding(&self, place: Place) -> Vec<u8> {
        [
            b"rahvo value\0".as_slice(),
            place.column.table.as_bytes(),
            b"\0",
            place.column.column.as_bytes(),
            b"\0",
            place.id.as_bytes(),
            self.id.as_bytes(),
        ]
        .concat()
    }
}

/// Encrypts and decrypts session data. `{:?}` shows no key.
#[derive(Debug, Clone)]
pub struct Vault {
    master: MasterKey,
}

impl Vault {
    pub fn new(master: MasterKey) -> Self {
        Self { master }
    }

    /// Makes the data key the first time, and checks that the master key opens it.
    pub async fn prepare(&self, db: &mut PgConnection) -> Result<(), VaultError> {
        let key = DataKey::generate();
        sqlx::query("INSERT INTO data_key (id, wrapped) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(key.id)
            .bind(self.master.wrap(&key))
            .execute(&mut *db)
            .await?;
        self.data_key(db, "").await.map(|_| ())
    }

    /// Encrypts `value` for `place`. Write it in the same transaction: until that
    /// ends, the data key can't be rotated.
    pub async fn seal(
        &self,
        db: &mut PgConnection,
        place: Place,
        value: &[u8],
    ) -> Result<Vec<u8>, VaultError> {
        Ok(self.data_key(db, "FOR SHARE").await?.seal(place, value))
    }

    /// Decrypts what [`Self::seal`] made for `place`.
    pub async fn open(
        &self,
        db: &mut PgConnection,
        place: Place,
        sealed: &[u8],
    ) -> Result<Vec<u8>, VaultError> {
        self.data_key(db, "").await?.open(place, sealed)
    }

    /// Encrypts the data key under `new` instead: the values stay as they are.
    pub async fn rotate_master_key(
        &self,
        db: &mut PgConnection,
        new: &MasterKey,
    ) -> Result<(), VaultError> {
        let mut tx = db.begin().await?;
        let key = self.data_key(&mut tx, "FOR UPDATE").await?;
        sqlx::query("UPDATE data_key SET wrapped = $1")
            .bind(new.wrap(&key))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Makes a new data key and encrypts every value of `columns` again with it;
    /// answers how many. All or nothing: until it ends, everyone else sees the
    /// old key and the old values.
    pub async fn rotate_data_key(
        &self,
        db: &mut PgConnection,
        columns: &[SealedColumn],
    ) -> Result<u64, VaultError> {
        let mut tx = db.begin().await?;
        let old = self.data_key(&mut tx, "FOR UPDATE").await?;
        let new = DataKey::generate();
        let mut count = 0;
        for &column in columns {
            let SealedColumn {
                table,
                column: name,
            } = column;
            // The names are constants of this program, never input.
            let rows: Vec<(Uuid, Vec<u8>)> = sqlx::query_as(&format!(
                r#"SELECT id, "{name}" FROM "{table}" WHERE "{name}" IS NOT NULL FOR UPDATE"#
            ))
            .fetch_all(&mut *tx)
            .await?;
            let update = format!(r#"UPDATE "{table}" SET "{name}" = $1 WHERE id = $2"#);
            for (id, sealed) in rows {
                let value = match old.open(column.of(id), &sealed) {
                    Ok(value) => value,
                    // Lost before, with a forgotten key: nothing to carry over.
                    Err(VaultError::UnknownDataKey) => continue,
                    Err(error) => return Err(error),
                };
                sqlx::query(&update)
                    .bind(new.seal(column.of(id), &value))
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                count += 1;
            }
        }
        sqlx::query("UPDATE data_key SET id = $1, wrapped = $2, created_at = now()")
            .bind(new.id)
            .bind(self.master.wrap(&new))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(count)
    }

    async fn data_key(&self, db: &mut PgConnection, lock: &str) -> Result<DataKey, VaultError> {
        let (id, wrapped): (Uuid, Vec<u8>) =
            sqlx::query_as(&format!("SELECT id, wrapped FROM data_key {lock}"))
                .fetch_optional(db)
                .await?
                .ok_or(VaultError::NoDataKey)?;
        self.master.unwrap(id, &wrapped)
    }
}

/// Drops the data key when its master key is lost. Every encrypted value is lost
/// with it; the server makes a new key when it starts. Answers whether there was one.
pub async fn forget_data_key(db: &mut PgConnection) -> Result<bool, VaultError> {
    let done = sqlx::query("DELETE FROM data_key").execute(db).await?;
    Ok(done.rows_affected() > 0)
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    rand::fill(&mut bytes).expect("the system gives random bytes");
    bytes
}

/// Nonce, then the encrypted bytes with their tag.
fn encrypt(key: &[u8; KEY_LEN], binding: &[u8], value: &[u8]) -> Vec<u8> {
    let key = RandomizedNonceKey::new(&AES_256_GCM, key).expect("the key has 32 bytes");
    let mut encrypted = value.to_vec();
    let nonce = key
        .seal_in_place_append_tag(Aad::from(binding), &mut encrypted)
        .expect("a session value is far below the limit of AES-GCM");
    [nonce.as_ref().as_slice(), &encrypted].concat()
}

fn decrypt(key: &[u8; KEY_LEN], binding: &[u8], encrypted: &[u8]) -> Option<Vec<u8>> {
    let (nonce, value) = encrypted.split_at_checked(NONCE_LEN)?;
    let key = RandomizedNonceKey::new(&AES_256_GCM, key).ok()?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut value = value.to_vec();
    let length = key
        .open_in_place(nonce, Aad::from(binding), &mut value)
        .ok()?
        .len();
    value.truncate(length);
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: SealedColumn = SealedColumn {
        table: "connections",
        column: "session_sealed",
    };

    fn place() -> Place {
        SESSION.of(Uuid::from_u128(1))
    }

    #[test]
    fn a_value_opens_where_it_was_sealed() {
        let key = DataKey::generate();
        let sealed = key.seal(place(), b"session-1");
        assert!(!sealed.windows(9).any(|part| part == b"session-1"));
        assert_eq!(key.open(place(), &sealed).unwrap(), b"session-1");
        assert_eq!(&sealed[1..17], key.id.as_bytes(), "the key id goes along");
        assert_ne!(sealed, key.seal(place(), b"session-1"), "a new nonce");
    }

    #[test]
    fn a_value_moved_to_another_place_does_not_open() {
        let key = DataKey::generate();
        let sealed = key.seal(place(), b"session-1");
        for elsewhere in [
            SESSION.of(Uuid::from_u128(2)),
            SealedColumn {
                table: "accounts",
                ..SESSION
            }
            .of(Uuid::from_u128(1)),
            SealedColumn {
                column: "uid_sealed",
                ..SESSION
            }
            .of(Uuid::from_u128(1)),
        ] {
            let error = key.open(elsewhere, &sealed).unwrap_err();
            assert!(matches!(error, VaultError::Damaged), "{error}");
        }
    }

    #[test]
    fn a_changed_value_does_not_open() {
        let key = DataKey::generate();
        let sealed = key.seal(place(), b"session-1");
        for at in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert!(key.open(place(), &changed).is_err(), "byte {at}");
        }
        for length in 0..sealed.len() {
            assert!(key.open(place(), &sealed[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn another_data_key_says_so() {
        let sealed = DataKey::generate().seal(place(), b"session-1");
        let error = DataKey::generate().open(place(), &sealed).unwrap_err();
        assert!(matches!(error, VaultError::UnknownDataKey), "{error}");
    }

    #[test]
    fn only_its_master_key_unwraps_a_data_key() {
        let (master, other) = (MasterKey([1; 32]), MasterKey([2; 32]));
        let key = DataKey::generate();
        let wrapped = master.wrap(&key);
        assert_eq!(wrapped.len(), 60, "as migration 0005 checks");
        assert_eq!(master.unwrap(key.id, &wrapped).unwrap().key, key.key);
        for result in [
            other.unwrap(key.id, &wrapped),
            master.unwrap(Uuid::from_u128(9), &wrapped),
        ] {
            assert!(matches!(result, Err(VaultError::WrongMasterKey)));
        }
    }

    #[test]
    fn a_master_key_is_32_bytes_in_base64() {
        let text = STANDARD.encode([7; 32]);
        assert_eq!(
            MasterKey::parse(&format!("{text}\n")),
            Ok(MasterKey([7; 32]))
        );
        for wrong in ["", "hush", &STANDARD.encode([7; 16]), &"ab".repeat(32)] {
            let error = MasterKey::parse(wrong).unwrap_err();
            assert!(wrong.is_empty() || !error.contains(wrong), "{error}");
        }
        assert_eq!(format!("{:?}", MasterKey([7; 32])), "MasterKey(…)");
    }
}
