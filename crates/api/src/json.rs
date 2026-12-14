//! A JSON request body whose refusals keep the API's error shape: axum's own
//! `Json` answers a malformed body in plain text.

use axum::{
    Json,
    extract::{FromRequest, Request, rejection::JsonRejection},
};
use serde::de::DeserializeOwned;

use crate::ApiError;

/// Like [`axum::Json`], but a body that is not the expected JSON is answered
/// `{"error": {"code": "bad_request", ...}}` with axum's status (400, 415 or 422).
pub(crate) struct JsonBody<T>(pub T);

impl<T, S> FromRequest<S> for JsonBody<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        Json::<T>::from_request(request, state)
            .await
            .map(|Json(body)| Self(body))
            .map_err(|rejection: JsonRejection| {
                ApiError::new(rejection.status(), "bad_request", rejection.body_text())
            })
    }
}
