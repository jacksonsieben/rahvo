#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// Sends one request to the router and returns its status and JSON body.
pub async fn send(app: Router, method: Method, path: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert_eq!(content_type, "application/json", "{path}");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

/// Checks the shape every error shares: `{"error": {"code", "message"}}`.
pub fn assert_error(body: &Value, code: &str) {
    let error = body["error"].as_object().expect("an `error` object");
    assert_eq!(error["code"], code, "{body}");
    assert!(
        error["message"].as_str().is_some_and(|m| !m.is_empty()),
        "{body}"
    );
    assert_eq!(error.len(), 2, "{body}");
    assert_eq!(body.as_object().unwrap().len(), 1, "{body}");
}

/// What a request in [`call`] got back.
pub struct Answer {
    pub status: StatusCode,
    pub headers: axum::http::HeaderMap,
    /// The JSON body, or `Value::Null` when there is none (204).
    pub body: Value,
}

impl Answer {
    /// The session cookie a response set, as a `Cookie` header to send back.
    pub fn session_cookie(&self) -> String {
        let set = self
            .headers
            .get("set-cookie")
            .expect("a Set-Cookie header")
            .to_str()
            .unwrap();
        set.split(';').next().unwrap().to_owned()
    }
}

/// Sends one request with an optional `Cookie` header and JSON body.
pub async fn call(
    app: &Router,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> Answer {
    match cookie {
        Some(cookie) => call_with(app, method, path, &[("cookie", cookie)], body).await,
        None => call_with(app, method, path, &[], body).await,
    }
}

/// Sends one request with these headers and an optional JSON body.
pub async fn call_with(
    app: &Router,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Answer {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        assert_eq!(
            headers.get("content-type").unwrap(),
            "application/json",
            "{path}"
        );
        serde_json::from_slice(&bytes).unwrap()
    };
    Answer {
        status,
        headers,
        body,
    }
}

/// The confirmation code in the last email [`rahvo_api::mail::Mailer::memory`]
/// sent to `to`: its line of six digits.
pub fn code_sent_to(mailer: &rahvo_api::mail::Mailer, to: &str) -> String {
    let sent = mailer.sent();
    let message = sent
        .iter()
        .rev()
        .find(|message| message.to == to)
        .unwrap_or_else(|| panic!("no email to {to}: {sent:?}"));
    message
        .text
        .lines()
        .find(|line| line.len() == 6 && line.chars().all(|c| c.is_ascii_digit()))
        .expect("a code in the email")
        .to_owned()
}
