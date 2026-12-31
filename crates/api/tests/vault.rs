//! The vault against Postgres (`DATABASE_URL`, as in `db.rs`).

mod common;

use axum::http::{Method, StatusCode};
use base64::{Engine, engine::general_purpose::STANDARD};
use common::call;
use rahvo_api::{
    AppState, app,
    vault::{MasterKey, SEALED_COLUMNS, SealedColumn, Vault, VaultError, forget_data_key},
};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// A table as the connections will be, only in these tests' databases.
const SECRET: SealedColumn = SealedColumn {
    table: "vault_test",
    column: "secret_sealed",
};

fn master(byte: u8) -> MasterKey {
    MasterKey::parse(&STANDARD.encode([byte; 32])).unwrap()
}

async fn create_table(db: &mut PgConnection) {
    sqlx::query("CREATE TABLE vault_test (id uuid PRIMARY KEY, secret_sealed bytea)")
        .execute(db)
        .await
        .unwrap();
}

async fn put(db: &mut PgConnection, vault: &Vault, id: Uuid, value: &str) {
    let sealed = vault
        .seal(db, SECRET.of(id), value.as_bytes())
        .await
        .unwrap();
    sqlx::query("INSERT INTO vault_test (id, secret_sealed) VALUES ($1, $2)")
        .bind(id)
        .bind(sealed)
        .execute(db)
        .await
        .unwrap();
}

async fn sealed(db: &mut PgConnection, id: Uuid) -> Vec<u8> {
    sqlx::query_scalar("SELECT secret_sealed FROM vault_test WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn get(db: &mut PgConnection, vault: &Vault, id: Uuid) -> Result<String, VaultError> {
    let sealed = sealed(db, id).await;
    let value = vault.open(db, SECRET.of(id), &sealed).await?;
    Ok(String::from_utf8(value).unwrap())
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_server_keeps_its_data_key(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    create_table(&mut db).await;
    let vault = Vault::new(master(1));
    let early = vault
        .seal(&mut db, SECRET.of(Uuid::from_u128(1)), b"x")
        .await;
    assert!(matches!(early, Err(VaultError::NoDataKey)));

    vault.prepare(&mut db).await.unwrap();
    let id = Uuid::from_u128(1);
    put(&mut db, &vault, id, "session-1").await;
    vault.prepare(&mut db).await.unwrap();
    assert_eq!(get(&mut db, &vault, id).await.unwrap(), "session-1");

    let wrong = Vault::new(master(2)).prepare(&mut db).await;
    assert!(matches!(wrong, Err(VaultError::WrongMasterKey)));
    assert_eq!(get(&mut db, &vault, id).await.unwrap(), "session-1");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_master_key_leaves_the_values_as_they_are(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    create_table(&mut db).await;
    let (old, new) = (Vault::new(master(1)), Vault::new(master(2)));
    old.prepare(&mut db).await.unwrap();
    let id = Uuid::from_u128(1);
    put(&mut db, &old, id, "session-1").await;
    let before = sealed(&mut db, id).await;

    old.rotate_master_key(&mut db, &master(2)).await.unwrap();
    assert_eq!(sealed(&mut db, id).await, before);
    assert_eq!(get(&mut db, &new, id).await.unwrap(), "session-1");
    let gone = get(&mut db, &old, id).await;
    assert!(matches!(gone, Err(VaultError::WrongMasterKey)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_data_key_encrypts_every_value_again(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    create_table(&mut db).await;
    let vault = Vault::new(master(1));
    vault.prepare(&mut db).await.unwrap();
    let ids = [Uuid::from_u128(1), Uuid::from_u128(2)];
    for id in ids {
        put(&mut db, &vault, id, &format!("session of {id}")).await;
    }
    sqlx::query("INSERT INTO vault_test (id) VALUES ($1)")
        .bind(Uuid::from_u128(3))
        .execute(&mut *db)
        .await
        .unwrap();
    let before = sealed(&mut db, ids[0]).await;

    let count = vault.rotate_data_key(&mut db, &[SECRET]).await.unwrap();
    assert_eq!(count, 2, "a row without a value is left alone");
    for id in ids {
        let value = get(&mut db, &vault, id).await.unwrap();
        assert_eq!(value, format!("session of {id}"));
    }
    assert_ne!(sealed(&mut db, ids[0]).await, before);
    let old = vault.open(&mut db, SECRET.of(ids[0]), &before).await;
    assert!(matches!(old, Err(VaultError::UnknownDataKey)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rotation_that_fails_changes_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    create_table(&mut db).await;
    let vault = Vault::new(master(1));
    vault.prepare(&mut db).await.unwrap();
    let (good, moved) = (Uuid::from_u128(1), Uuid::from_u128(2));
    put(&mut db, &vault, good, "session-1").await;
    // A value copied from another row.
    sqlx::query("INSERT INTO vault_test SELECT $1, secret_sealed FROM vault_test")
        .bind(moved)
        .execute(&mut *db)
        .await
        .unwrap();

    let error = vault.rotate_data_key(&mut db, &[SECRET]).await;
    assert!(matches!(error, Err(VaultError::Damaged)));
    assert_eq!(get(&mut db, &vault, good).await.unwrap(), "session-1");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_master_key_can_be_left_behind(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    create_table(&mut db).await;
    assert!(!forget_data_key(&mut db).await.unwrap());
    let lost = Vault::new(master(1));
    lost.prepare(&mut db).await.unwrap();
    let id = Uuid::from_u128(1);
    put(&mut db, &lost, id, "session-1").await;

    assert!(forget_data_key(&mut db).await.unwrap());
    let vault = Vault::new(master(2));
    vault.prepare(&mut db).await.unwrap();
    let value = get(&mut db, &vault, id).await;
    assert!(matches!(value, Err(VaultError::UnknownDataKey)));
    // And it doesn't stop a later rotation.
    assert_eq!(vault.rotate_data_key(&mut db, &[SECRET]).await.unwrap(), 0);
}

/// Or `rotate-data-key` would leave that column under a key that is gone.
#[sqlx::test(migrations = "../../migrations")]
async fn every_sealed_column_is_in_the_rotation(pool: PgPool) {
    let found: Vec<(String, String)> = sqlx::query_as(
        r"
        SELECT table_name::text, column_name::text
        FROM information_schema.columns
        WHERE table_schema = 'public' AND column_name LIKE '%\_sealed'
        ORDER BY 1, 2
        ",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut listed: Vec<(String, String)> = SEALED_COLUMNS
        .iter()
        .map(|sealed| (sealed.table.to_owned(), sealed.column.to_owned()))
        .collect();
    listed.sort();
    assert_eq!(found, listed);
}

/// Restricted mode: without credentials the server works and says so.
#[sqlx::test(migrations = "../../migrations")]
async fn a_server_without_credentials_says_so(pool: PgPool) {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    let app = app(state);
    let account = json!({
        "code": "K7QM-4TPA",
        "name": "Alex Doe",
        "email": "alex@example.com",
        "password": "a long passphrase",
    });
    let answer = call(&app, Method::POST, "/api/setup", None, Some(account)).await;
    assert_eq!(answer.status, StatusCode::CREATED);
    let cookie = answer.session_cookie();
    let path = "/api/open-banking";
    let answer = call(&app, Method::GET, path, Some(&cookie), None).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(
        answer.body,
        json!({
            "configured": false,
            "country": "PT",
            "trading212": false,
            "edenred": false,
        })
    );
}
