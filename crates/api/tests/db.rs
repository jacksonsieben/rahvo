//! The API against Postgres. Needs `DATABASE_URL` (a role that may create
//! databases): each test gets a fresh database with every migration applied.

mod common;

use axum::http::{Method, StatusCode};
use common::send;
use rahvo_api::{AppState, app};
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn health_is_ok_with_a_database(pool: PgPool) {
    let (status, body) = send(app(AppState::new(pool)), Method::GET, "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        serde_json::json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") })
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn users_get_an_id_by_default(pool: PgPool) {
    let id: uuid::Uuid = sqlx::query_scalar("INSERT INTO users DEFAULT VALUES RETURNING id")
        .fetch_one(&pool)
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

/// VISION principle 8: every row belongs to a user. Any table a migration adds
/// must have a non-null `user_id` that references `users`. The one exception is
/// `data_key` (migration 0005): the server's own key, nothing of anybody's.
#[sqlx::test(migrations = "../../migrations")]
async fn every_table_belongs_to_a_user(pool: PgPool) {
    let offenders: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT t.table_name::text
        FROM information_schema.tables t
        WHERE t.table_schema = 'public'
          AND t.table_type = 'BASE TABLE'
          -- The server's own key, and public exchange rates: nobody's data.
          AND t.table_name NOT IN ('users', '_sqlx_migrations', 'data_key', 'reference_rates')
          AND NOT (
            EXISTS (
              SELECT 1
              FROM information_schema.columns c
              WHERE c.table_schema = t.table_schema
                AND c.table_name = t.table_name
                AND c.column_name = 'user_id'
                AND c.is_nullable = 'NO'
            )
            AND EXISTS (
              SELECT 1
              FROM pg_constraint k
              JOIN pg_attribute a
                ON a.attrelid = k.conrelid AND a.attnum = ANY (k.conkey)
              WHERE k.contype = 'f'
                AND k.conrelid = format('public.%I', t.table_name)::regclass
                AND k.confrelid = 'public.users'::regclass
                AND a.attname = 'user_id'
            )
          )
        ORDER BY 1
        "#,
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        offenders.is_empty(),
        "tables without a non-null user_id referencing users: {offenders:?}"
    );
}
