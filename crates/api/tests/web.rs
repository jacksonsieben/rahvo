//! The API serving the compiled app (`RAHVO_WEB_DIR`), without a database.

mod common;

use std::{path::PathBuf, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::{assert_error, send};
use http_body_util::BodyExt;
use rahvo_api::{AppState, app};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

const INDEX: &str = "<!doctype html><title>Rahvo</title><div id=\"app\"></div>";
const SCRIPT: &str = "console.log('rahvo');";

/// A built app in a fresh folder: `index.html` and one hashed asset.
struct WebDir(PathBuf);

impl WebDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("rahvo-web-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("index.html"), INDEX).unwrap();
        std::fs::write(dir.join("assets/index-abc123.js"), SCRIPT).unwrap();
        Self(dir)
    }

    /// The router, with a pool that never reaches a database.
    fn app(&self) -> Router {
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(500))
            .connect_lazy("postgres://rahvo:rahvo@127.0.0.1:1/rahvo")
            .unwrap();
        app(AppState::new(pool).with_web_dir(Some(self.0.clone())))
    }
}

impl Drop for WebDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Answer {
    status: StatusCode,
    content_type: String,
    cache_control: String,
    body: String,
}

async fn get(app: Router, path: &str, accept: &str) -> Answer {
    let request = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header(header::ACCEPT, accept)
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    let (content_type, cache_control) =
        (header(header::CONTENT_TYPE), header(header::CACHE_CONTROL));
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    Answer {
        status,
        content_type,
        cache_control,
        body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}

const BROWSER: &str = "text/html,application/xhtml+xml,*/*;q=0.8";

#[tokio::test]
async fn root_is_the_app() {
    let web = WebDir::new("root");
    let answer = get(web.app(), "/", BROWSER).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert!(
        answer.content_type.starts_with("text/html"),
        "{}",
        answer.content_type
    );
    assert_eq!(answer.cache_control, "no-cache");
    assert_eq!(answer.body, INDEX);
}

#[tokio::test]
async fn assets_are_served_and_cached_for_good() {
    let web = WebDir::new("assets");
    let answer = get(web.app(), "/assets/index-abc123.js", "*/*").await;
    assert_eq!(answer.status, StatusCode::OK);
    assert!(
        answer.content_type.contains("javascript"),
        "{}",
        answer.content_type
    );
    assert!(
        answer.cache_control.contains("immutable"),
        "{}",
        answer.cache_control
    );
    assert_eq!(answer.body, SCRIPT);
}

#[tokio::test]
async fn a_page_of_the_app_falls_back_to_index_html() {
    let web = WebDir::new("page");
    let answer = get(web.app(), "/mes/2026-12", BROWSER).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body, INDEX);
}

#[tokio::test]
async fn a_missing_file_is_a_json_404() {
    let web = WebDir::new("missing");
    let (status, body) = send(web.app(), Method::GET, "/assets/nope.js").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[tokio::test]
async fn the_api_space_never_falls_back_to_the_app() {
    let web = WebDir::new("api");
    let answer = get(web.app(), "/api/nope", BROWSER).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(answer.content_type, "application/json");
}

#[tokio::test]
async fn health_stays_json_for_a_browser() {
    let web = WebDir::new("health");
    let answer = get(web.app(), "/health", BROWSER).await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer.content_type, "application/json");
}

#[tokio::test]
async fn other_methods_are_json_404s() {
    let web = WebDir::new("post");
    let (status, body) = send(web.app(), Method::POST, "/").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[tokio::test]
async fn no_path_leaves_the_folder() {
    let web = WebDir::new("traversal");
    let (status, _) = send(web.app(), Method::GET, "/../../etc/passwd").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_icons_are_served_with_their_types() {
    let web = WebDir::new("icons");
    let files = [
        ("favicon.ico", "image/x-icon"),
        ("favicon.svg", "image/svg+xml"),
        ("apple-touch-icon.png", "image/png"),
        ("icon-192.png", "image/png"),
        ("manifest.webmanifest", "application/manifest+json"),
    ];
    for (name, _) in files {
        std::fs::write(web.0.join(name), name).unwrap();
    }
    for (name, content_type) in files {
        let answer = get(web.app(), &format!("/{name}"), BROWSER).await;
        assert_eq!(answer.status, StatusCode::OK, "{name}");
        assert_eq!(answer.content_type, content_type, "{name}");
        assert_eq!(answer.body, name);
    }
}
