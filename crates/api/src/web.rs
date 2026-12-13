//! The compiled app (`app/dist`), served by the API from `RAHVO_WEB_DIR`, so one
//! image and one origin carry both.
//!
//! The API's own routes come first. For anything else, a `GET` or `HEAD` outside
//! `/api/` answers the file of that path when it exists. A page the browser asks
//! for (`Accept: text/html`) that is not a file gets `index.html`, so the app's
//! own routes work on reload. Everything else stays a JSON `not_found`.

use std::{
    convert::Infallible,
    path::{Path, PathBuf},
};

use axum::{
    BoxError,
    body::{Body, Bytes, HttpBody},
    extract::{Request, State},
    http::{self, HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use tower::{Service, ServiceExt};
use tower_http::services::{ServeDir, ServeFile};

use crate::{AppState, error};

/// Vite names the files in `assets/` by their content hash: they never change.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// Everything else, `index.html` above all, is checked again on each load.
const REVALIDATE: &str = "no-cache";

/// Whether `dir` holds a built app.
pub fn is_app_dir(dir: &Path) -> bool {
    dir.join("index.html").is_file()
}

pub(crate) async fn fallback(State(state): State<AppState>, request: Request) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    if let Some(dir) = state.web_dir.as_deref()
        && matches!(method, Method::GET | Method::HEAD)
        && !is_api(uri.path())
    {
        let wants_page = accepts_html(request.headers());
        let response = serve(ServeDir::new(dir), request).await;
        if response.status() != StatusCode::NOT_FOUND {
            return with_cache_control(response, uri.path().starts_with("/assets/"));
        }
        if wants_page {
            let index = Request::builder()
                .method(method)
                .uri("/")
                .body(Body::empty())
                .expect("a valid request");
            let response = serve(ServeFile::new(index_html(dir)), index).await;
            return with_cache_control(response, false);
        }
    }
    error::not_found(method, uri).await.into_response()
}

fn is_api(path: &str) -> bool {
    path == "/api" || path.starts_with("/api/")
}

fn accepts_html(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| value.contains("text/html"))
}

fn index_html(dir: &Path) -> PathBuf {
    dir.join("index.html")
}

async fn serve<S, B>(service: S, request: Request) -> Response
where
    S: Service<Request, Response = http::Response<B>, Error = Infallible>,
    B: HttpBody<Data = Bytes> + Send + 'static,
    B::Error: Into<BoxError>,
{
    match service.oneshot(request).await {
        Ok(response) => response.map(Body::new),
        Err(never) => match never {},
    }
}

fn with_cache_control(mut response: Response, immutable: bool) -> Response {
    if response.status().is_success() {
        let value = if immutable { IMMUTABLE } else { REVALIDATE };
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    }
    response
}
