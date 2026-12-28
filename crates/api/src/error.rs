//! The one shape of every error the API answers:
//!
//! ```json
//! { "error": { "code": "not_found", "message": "No route for GET /nope" } }
//! ```
//!
//! `code` is stable and meant for programs (snake_case); `message` is for people
//! and may change. Internal details (SQL, stack traces) are logged, never sent.

use axum::{
    Json,
    http::{Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct Body<'a> {
    error: Detail<'a>,
}

#[derive(Serialize)]
struct Detail<'a> {
    code: &'a str,
    message: &'a str,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", message)
    }

    /// No session, or one that ended: the app shows "Sign in".
    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Sign in to continue",
        )
    }

    /// Signed in, but not allowed to do this.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", message)
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "unavailable", message)
    }

    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Something went wrong on the server",
        )
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Body {
            error: Detail {
                code: self.code,
                message: &self.message,
            },
        };
        (self.status, Json(body)).into_response()
    }
}

/// A database error is logged and answered as a generic `internal` error.
impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "database error");
        Self::internal()
    }
}

/// A field the domain refused (`rahvo_domain::auth::Invalid`): 400 with its code.
impl From<rahvo_domain::auth::Invalid> for ApiError {
    fn from(invalid: rahvo_domain::auth::Invalid) -> Self {
        Self::new(StatusCode::BAD_REQUEST, invalid.code(), invalid.message())
    }
}

/// A new access token the domain refused: 400 with its code.
impl From<rahvo_domain::access_token::Invalid> for ApiError {
    fn from(invalid: rahvo_domain::access_token::Invalid) -> Self {
        Self::new(StatusCode::BAD_REQUEST, invalid.code(), invalid.message())
    }
}

/// Something written by hand that the domain refused: 400 with its code.
impl From<rahvo_domain::record::Invalid> for ApiError {
    fn from(invalid: rahvo_domain::record::Invalid) -> Self {
        Self::new(StatusCode::BAD_REQUEST, invalid.code(), invalid.message())
    }
}

pub(crate) async fn not_found(method: Method, uri: Uri) -> ApiError {
    ApiError::not_found(format!("No route for {method} {}", uri.path()))
}

pub(crate) async fn method_not_allowed(method: Method, uri: Uri) -> ApiError {
    ApiError::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        format!("{method} is not allowed on {}", uri.path()),
    )
}
