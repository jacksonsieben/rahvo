//! Encryption of backups that leave the server (spec 02, "Backup encryption").
//!
//! A backup is encrypted to a **recipient key pair** the operator makes off the
//! server: the server only has the public part, so whoever takes it, or the
//! backup, can't read old backups. The key exchange is hybrid, ML-KEM-768 and
//! X25519 combined as in X-Wing (draft-connolly-cfrg-xwing-kem), and holds while
//! either of the two does.
//!
//! An encrypted backup is:
//!
//! | Bytes | What |
//! |---|---|
//! | 8 | `RAHVOBK1` |
//! | 1088 | the ML-KEM-768 ciphertext |
//! | 32 | the X25519 ephemeral public key |
//! | the rest | AES-256-GCM chunks of 64 KiB, each with its 16-byte tag |
//!
//! A chunk's nonce is its number (11 bytes, big-endian) and a last byte that is
//! 1 only in the final chunk, so chunks can't be dropped, swapped or cut off at
//! the end. The header is the associated data of every chunk. Each backup has
//! its own key, so numbers as nonces never repeat under one.

use std::{
    fmt,
    io::{self, Read, Write},
};

use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    agreement::{self, PrivateKey, UnparsedPublicKey, X25519},
    digest::{SHA3_256, digest},
    encoding::{AsBigEndian, Curve25519SeedBin},
    error::Unspecified,
    kem::{AlgorithmId, DecapsulationKey, EncapsulationKey, ML_KEM_768},
};
use base64::{Engine, engine::general_purpose::STANDARD};

const MAGIC: &[u8; 8] = b"RAHVOBK1";
const ML_KEM_PUBLIC_LEN: usize = 1184;
const ML_KEM_PRIVATE_LEN: usize = 2400;
const ML_KEM_CIPHERTEXT_LEN: usize = 1088;
const X25519_LEN: usize = 32;
const HEADER_LEN: usize = MAGIC.len() + ML_KEM_CIPHERTEXT_LEN + X25519_LEN;
const CHUNK: usize = 64 * 1024;
const TAG_LEN: usize = 16;
/// `\./` and `/^\`, from the draft.
const X_WING_LABEL: &[u8; 6] = br"\.//^\";

pub(crate) const PUBLIC_PREFIX: &str = "rahvo-backup-public-1:";
const PRIVATE_PREFIX: &str = "rahvo-backup-private-1:";

#[derive(Debug)]
pub enum BackupError {
    Io(io::Error),
    /// Not a key Rahvo made; says which kind was expected.
    BadKey(&'static str),
    /// Does not begin as an encrypted backup does.
    NotABackup,
    /// The first chunk does not open.
    WrongKeyOrDamaged,
    /// A later chunk does not open, or the end is missing.
    Damaged,
    Crypto,
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::BadKey(prefix) => write!(f, "not a backup key: it starts with {prefix}"),
            Self::NotABackup => f.write_str("not a backup that Rahvo encrypted"),
            Self::WrongKeyOrDamaged => {
                f.write_str("the backup is for another key, or it is damaged")
            }
            Self::Damaged => f.write_str(
                "the backup is damaged or incomplete: throw away what was decrypted so far",
            ),
            Self::Crypto => f.write_str("the cryptography failed"),
        }
    }
}

impl std::error::Error for BackupError {}

impl From<io::Error> for BackupError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<Unspecified> for BackupError {
    fn from(_: Unspecified) -> Self {
        Self::Crypto
    }
}

/// The public part: encrypts backups, opens none.
pub struct Recipient {
    ml_kem: EncapsulationKey<AlgorithmId>,
    x25519: [u8; X25519_LEN],
}

impl Recipient {
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        let wrong = || BackupError::BadKey(PUBLIC_PREFIX);
        let bytes = decode(text, PUBLIC_PREFIX).ok_or_else(wrong)?;
        Self::from_bytes(&bytes).ok_or_else(wrong)
    }

    /// An X-Wing encapsulation key: the ML-KEM-768 key, then the X25519 key.
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (ml_kem, x25519) = bytes.split_at_checked(ML_KEM_PUBLIC_LEN)?;
        Some(Self {
            ml_kem: EncapsulationKey::new(&ML_KEM_768, ml_kem).ok()?,
            x25519: x25519.try_into().ok()?,
        })
    }

    /// A new key, and the two ciphertexts that give it to the private part.
    fn encapsulate(&self) -> Result<(Vec<u8>, [u8; 32]), Unspecified> {
        let (ml_kem_ciphertext, ml_kem_secret) = self.ml_kem.encapsulate()?;
        let ephemeral = PrivateKey::generate(&X25519)?;
        let x25519_ciphertext = ephemeral.compute_public_key()?;
        let x25519_secret = exchange(&ephemeral, &self.x25519)?;
        let key = combine(
            ml_kem_secret.as_ref(),
            &x25519_secret,
            x25519_ciphertext.as_ref(),
            &self.x25519,
        );
        let ciphertext = [ml_kem_ciphertext.as_ref(), x25519_ciphertext.as_ref()].concat();
        Ok((ciphertext, key))
    }
}

/// The private part: opens backups. It belongs off the server.
pub struct Identity {
    ml_kem: DecapsulationKey<AlgorithmId>,
    x25519: PrivateKey,
}

impl Identity {
    /// Reads the file [`generate`] makes: lines that start with `#` are notes.
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        let wrong = || BackupError::BadKey(PRIVATE_PREFIX);
        let line = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .ok_or_else(wrong)?;
        let bytes = decode(line, PRIVATE_PREFIX).ok_or_else(wrong)?;
        Self::from_bytes(&bytes).ok_or_else(wrong)
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (ml_kem, x25519) = bytes.split_at_checked(ML_KEM_PRIVATE_LEN)?;
        Some(Self {
            ml_kem: DecapsulationKey::new(&ML_KEM_768, ml_kem).ok()?,
            x25519: PrivateKey::from_private_key(&X25519, x25519).ok()?,
        })
    }

    fn decapsulate(&self, ciphertext: &[u8]) -> Result<[u8; 32], Unspecified> {
        let (ml_kem, x25519) = ciphertext
            .split_at_checked(ML_KEM_CIPHERTEXT_LEN)
            .ok_or(Unspecified)?;
        let ml_kem_secret = self.ml_kem.decapsulate(ml_kem.into())?;
        let x25519_secret = exchange(&self.x25519, x25519)?;
        Ok(combine(
            ml_kem_secret.as_ref(),
            &x25519_secret,
            x25519,
            self.x25519.compute_public_key()?.as_ref(),
        ))
    }
}

/// A new key pair, as the texts [`Identity::parse`] and [`Recipient::parse`] read.
pub struct KeyPair {
    pub private: String,
    pub public: String,
}

pub fn generate() -> Result<KeyPair, BackupError> {
    let ml_kem = DecapsulationKey::generate(&ML_KEM_768)?;
    let x25519 = PrivateKey::generate(&X25519)?;
    let x25519_private: Curve25519SeedBin<'_> = x25519.as_be_bytes()?;
    let private = [ml_kem.key_bytes()?.as_ref(), x25519_private.as_ref()].concat();
    let public = [
        ml_kem.encapsulation_key()?.key_bytes()?.as_ref(),
        x25519.compute_public_key()?.as_ref(),
    ]
    .concat();
    Ok(KeyPair {
        private: format!("{PRIVATE_PREFIX}{}", STANDARD.encode(private)),
        public: format!("{PUBLIC_PREFIX}{}", STANDARD.encode(public)),
    })
}

fn decode(text: &str, prefix: &str) -> Option<Vec<u8>> {
    STANDARD.decode(text.trim().strip_prefix(prefix)?).ok()
}

fn exchange(private: &PrivateKey, public: &[u8]) -> Result<[u8; 32], Unspecified> {
    let public = UnparsedPublicKey::new(&X25519, public);
    agreement::agree(private, public, Unspecified, |secret| {
        secret.try_into().map_err(|_| Unspecified)
    })
}

/// X-Wing's combiner (section 5.3 of the draft).
fn combine(
    ml_kem_secret: &[u8],
    x25519_secret: &[u8],
    x25519_ciphertext: &[u8],
    x25519_public: &[u8],
) -> [u8; 32] {
    let input = [
        ml_kem_secret,
        x25519_secret,
        x25519_ciphertext,
        x25519_public,
        X_WING_LABEL,
    ]
    .concat();
    digest(&SHA3_256, &input)
        .as_ref()
        .try_into()
        .expect("SHA3-256 gives 32 bytes")
}

/// Encrypts everything `input` has to `output`.
pub fn encrypt(
    recipient: &Recipient,
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), BackupError> {
    let (ciphertext, key) = recipient.encapsulate()?;
    let header = [MAGIC.as_slice(), &ciphertext].concat();
    let key = chunk_key(&key)?;
    output.write_all(&header)?;

    let mut number = 0;
    let mut chunk = read_up_to(&mut input, CHUNK)?;
    loop {
        // A short chunk is the end; after a full one, look whether more comes.
        let next = if chunk.len() < CHUNK {
            Vec::new()
        } else {
            read_up_to(&mut input, CHUNK)?
        };
        let last = next.is_empty();
        key.seal_in_place_append_tag(nonce(number, last), Aad::from(&header), &mut chunk)?;
        output.write_all(&chunk)?;
        if last {
            output.flush()?;
            return Ok(());
        }
        chunk = next;
        number += 1;
    }
}

/// Decrypts what [`encrypt`] made. Writes each chunk once it is checked; after an
/// error, what was written is a part of the backup and must not be used.
pub fn decrypt(
    identity: &Identity,
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), BackupError> {
    let header = read_up_to(&mut input, HEADER_LEN)?;
    if header.len() < HEADER_LEN || !header.starts_with(MAGIC) {
        return Err(BackupError::NotABackup);
    }
    let key = identity
        .decapsulate(&header[MAGIC.len()..])
        .map_err(|_| BackupError::WrongKeyOrDamaged)?;
    let key = chunk_key(&key)?;

    let mut number = 0;
    let mut chunk = read_up_to(&mut input, CHUNK + TAG_LEN)?;
    loop {
        let next = if chunk.len() < CHUNK + TAG_LEN {
            Vec::new()
        } else {
            read_up_to(&mut input, CHUNK + TAG_LEN)?
        };
        let last = next.is_empty();
        let plain = key
            .open_in_place(nonce(number, last), Aad::from(&header), &mut chunk)
            .map_err(|_| match number {
                0 => BackupError::WrongKeyOrDamaged,
                _ => BackupError::Damaged,
            })?;
        output.write_all(plain)?;
        if last {
            output.flush()?;
            return Ok(());
        }
        chunk = next;
        number += 1;
    }
}

fn chunk_key(key: &[u8; 32]) -> Result<LessSafeKey, Unspecified> {
    Ok(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key)?))
}

fn nonce(number: u64, last: bool) -> Nonce {
    let mut bytes = [0; NONCE_LEN];
    bytes[3..11].copy_from_slice(&number.to_be_bytes());
    bytes[11] = last.into();
    Nonce::assume_unique_for_key(bytes)
}

/// `length` bytes, or fewer at the end of `input`.
fn read_up_to(input: &mut impl Read, length: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(length + TAG_LEN);
    input.take(length as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    /// A test vector of the draft. `sk_m_expanded` and `sk_x` are its 32-byte
    /// `sk` expanded as the draft says (SHAKE256, then ML-KEM-768 key
    /// generation), which aws-lc-rs can't do from a seed.
    #[derive(Deserialize)]
    struct Vector {
        ss: String,
        pk: String,
        ct: String,
        sk_m_expanded: String,
        sk_x: String,
    }

    fn vectors() -> Vec<Vector> {
        serde_json::from_str(include_str!("../tests/fixtures/xwing/vectors.json")).unwrap()
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn x_wing_gives_the_shared_secrets_of_the_draft() {
        let vectors = vectors();
        assert_eq!(vectors.len(), 3);
        for vector in vectors {
            let private = [hex(&vector.sk_m_expanded), hex(&vector.sk_x)].concat();
            let identity = Identity::from_bytes(&private).unwrap();
            assert_eq!(
                identity.x25519.compute_public_key().unwrap().as_ref(),
                &hex(&vector.pk)[ML_KEM_PUBLIC_LEN..]
            );
            let secret = identity.decapsulate(&hex(&vector.ct)).unwrap();
            assert_eq!(secret.as_slice(), hex(&vector.ss));

            // And the other way, to the draft's public key.
            let recipient = Recipient::from_bytes(&hex(&vector.pk)).unwrap();
            let (ciphertext, secret) = recipient.encapsulate().unwrap();
            assert_eq!(identity.decapsulate(&ciphertext).unwrap(), secret);
        }
    }

    fn pair() -> (Recipient, Identity) {
        let pair = generate().unwrap();
        (
            Recipient::parse(&pair.public).unwrap(),
            Identity::parse(&format!("# a note\n\n{}\n", pair.private)).unwrap(),
        )
    }

    fn encrypted(recipient: &Recipient, plain: &[u8]) -> Vec<u8> {
        let mut output = Vec::new();
        encrypt(recipient, plain, &mut output).unwrap();
        output
    }

    fn decrypted(identity: &Identity, input: &[u8]) -> Result<Vec<u8>, BackupError> {
        let mut output = Vec::new();
        decrypt(identity, input, &mut output).map(|()| output)
    }

    #[test]
    fn a_backup_of_any_length_comes_back() {
        let (recipient, identity) = pair();
        for length in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK] {
            let plain: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
            let backup = encrypted(&recipient, &plain);
            let chunks = length.div_ceil(CHUNK).max(1);
            assert_eq!(backup.len(), HEADER_LEN + length + chunks * TAG_LEN);
            assert_eq!(decrypted(&identity, &backup).unwrap(), plain, "{length}");
        }
    }

    #[test]
    fn every_backup_has_its_own_key() {
        let (recipient, _) = pair();
        let (one, two) = (encrypted(&recipient, b"x"), encrypted(&recipient, b"x"));
        assert_ne!(one[MAGIC.len()..], two[MAGIC.len()..]);
    }

    #[test]
    fn another_key_opens_nothing() {
        let backup = encrypted(&pair().0, b"the month");
        let error = decrypted(&pair().1, &backup).unwrap_err();
        assert!(matches!(error, BackupError::WrongKeyOrDamaged), "{error}");
    }

    #[test]
    fn a_cut_swapped_or_changed_backup_is_refused() {
        let (recipient, identity) = pair();
        let backup = encrypted(&recipient, &vec![7; 2 * CHUNK + 10]);
        let chunk = CHUNK + TAG_LEN;
        let (first, second) = (HEADER_LEN, HEADER_LEN + chunk);

        // At the end of a chunk, inside one, and with nothing but the header.
        for length in [second, second + chunk, backup.len() - 1, HEADER_LEN] {
            assert!(decrypted(&identity, &backup[..length]).is_err(), "{length}");
        }
        let mut swapped = backup[..first].to_vec();
        swapped.extend(&backup[second..second + chunk]);
        swapped.extend(&backup[first..second]);
        swapped.extend(&backup[second + chunk..]);
        assert!(decrypted(&identity, &swapped).is_err());

        // The magic, both ciphertexts, a chunk and its tag.
        for at in [0, 8, 8 + ML_KEM_CIPHERTEXT_LEN, first, backup.len() - 1] {
            let mut changed = backup.clone();
            changed[at] ^= 1;
            assert!(decrypted(&identity, &changed).is_err(), "byte {at}");
        }
        let longer = [backup.as_slice(), b"more"].concat();
        assert!(decrypted(&identity, &longer).is_err());
    }

    #[test]
    fn what_is_not_a_backup_or_a_key_says_so() {
        let (_, identity) = pair();
        let error = decrypted(&identity, b"PGDMP").unwrap_err();
        assert!(matches!(error, BackupError::NotABackup), "{error}");

        let pair = generate().unwrap();
        for text in ["", "nope", &pair.private, &pair.public[..100]] {
            assert!(Recipient::parse(text).is_err());
        }
        for text in ["", "# only a note", &pair.public, &pair.private[..100]] {
            let Err(error) = Identity::parse(text) else {
                panic!("read a key that is not one");
            };
            assert!(!error.to_string().contains(&pair.private[30..60]));
        }
    }
}
