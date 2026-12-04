//! Error wrapper for axum response
use axum::{http::StatusCode, response::IntoResponse};

pub struct HandlerError(anyhow::Error);

impl IntoResponse for HandlerError {
    fn into_response(self) -> axum::response::Response {
        eprintln!("Handler failed: {}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, self.0.to_string()).into_response()
    }
}

impl<E> From<E> for HandlerError
where
    E: Into<anyhow::Error>,
{
    fn from(error: E) -> Self {
        Self(error.into())
    }
}
