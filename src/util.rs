//! XML utility functions
use std::borrow::Cow;

use axum::{
    http::header,
    response::{IntoResponse, Response},
};

/// Create a `text/xml` response with the given xml body.
pub fn xml(body: impl Into<Cow<'static, str>>) -> Response {
    (
        [(header::CONTENT_TYPE, "text/xml; charset=\"utf-8\"")],
        body.into(),
    )
        .into_response()
}

// Escape string `s` for xml encoding.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Extract tag value from xml element name.
pub fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(&xml[start..end])
}
