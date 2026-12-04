//! Route handler functions
use std::sync::Arc;

use crate::{
    AppState, CONTENT_DIRECTORY, MEDIA_SERVER,
    error::HandlerError,
    types::Kind,
    util::{esc, tag, xml},
};
use anyhow::Context as _;
use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use tower::ServiceExt as _;
use tower_http::services::ServeFile;

/// `/cd/control` endpoint handler.
/// Content directory browse requests.
pub async fn control(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<Response, HandlerError> {
    let action = headers
        .get("soapaction")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim_matches('"').split('#').nth(1))
        .context("Invalid soap action for control")?
        .to_string();

    let action_response = match action.as_str() {
        "Browse" => {
            let object_id = tag(&body, "ObjectID")
                .and_then(|id| id.parse::<usize>().ok())
                .unwrap_or(0);
            let flag = tag(&body, "BrowseFlag").unwrap_or("BrowseDirectChildren");
            let start = tag(&body, "StartingIndex")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let count = tag(&body, "RequestedCount")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let Browse {
                number_returned,
                total_matches,
                didl,
            } = browse(&state, object_id, flag, start, count);
            format!(
                "<Result>{}</Result><NumberReturned>{number_returned}</NumberReturned>\
                 <TotalMatches>{total_matches}</TotalMatches><UpdateID>1</UpdateID>",
                esc(&didl)
            )
        }
        "GetSystemUpdateID" => "<Id>1</Id>".into(),
        "GetSearchCapabilities" => "<SearchCaps></SearchCaps>".into(),
        "GetSortCapabilities" => "<SortCaps></SortCaps>".into(),
        action => {
            eprintln!("Unsupported control action: {action}");
            return Ok(StatusCode::NOT_IMPLEMENTED.into_response());
        }
    };

    Ok(xml(format!(
        include_str!("../xml_template/control.xml"),
        action = action,
        action_response = action_response,
        CONTENT_DIRECTORY = CONTENT_DIRECTORY
    )))
}

/// `/desc.xml` endpoint
/// Informs client that we are a media server with content directory service.
/// URI's are provided for content directory service actions.
pub async fn device_desc(State(state): State<Arc<AppState>>) -> Response {
    xml(format!(
        include_str!("../xml_template/desc.xml"),
        MEDIA_SERVER = MEDIA_SERVER,
        name = state.hostname,
        uuid = state.uuid,
        CONTENT_DIRECTORY = CONTENT_DIRECTORY,
    ))
}

/// `/media/:id` endpoint
/// Serves the requested media file for playback by the client.
#[axum::debug_handler]
pub async fn media(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    req: Request<Body>,
) -> Result<Response, HandlerError> {
    let id = id.parse::<usize>().context("Invalid media id")?;
    let path = state
        .nodes
        .read()
        .unwrap()
        .by_id(id)
        .map(|node| node.path.to_path_buf());
    Ok(match path {
        Some(path) => ServeFile::new(path).oneshot(req).await?.into_response(),
        None => {
            eprintln!("Media id {id} not found");
            StatusCode::NOT_FOUND.into_response()
        }
    })
}

/// `/cd.xml` endpoint
pub async fn scpd() -> impl IntoResponse {
    xml(SCPD.to_string())
}

// ----- Utility functions. ---------------------------------------------------

/// Browse items
struct Browse {
    /// Number of items returned.
    pub number_returned: usize,
    /// Total matches.
    pub total_matches: usize,
    /// Digital item declaration language tag.
    pub didl: String,
}

fn browse(state: &AppState, object_id: usize, flag: &str, start: usize, count: usize) -> Browse {
    let nodes = state.nodes.read().unwrap();

    let Some(node) = nodes.by_id(object_id) else {
        eprintln!("Could not find node for object id: {object_id}");
        return Browse {
            didl: format!(include_str!("../xml_template/browse.xml"), items = ""),
            number_returned: 0,
            total_matches: 0,
        };
    };

    let nodes = if flag == "BrowseMetadata" {
        vec![node]
    } else {
        match &node.kind {
            Kind::Container { children } => children
                .iter()
                .filter_map(|child| nodes.by_path(child))
                .collect(),
            Kind::Media { .. } => vec![],
        }
    };

    let total_matches = nodes.len();
    let take = if count == 0 { total_matches } else { count };
    let mut items = String::new();
    let mut number_returned = 0;
    for &node in nodes.iter().skip(start).take(take) {
        items.push_str(&node.as_didl_item(state));
        number_returned += 1;
    }
    Browse {
        didl: format!(include_str!("../xml_template/browse.xml"), items = items),
        number_returned,
        total_matches,
    }
}

/// Service control protocol description
#[rustfmt::skip]
static SCPD: &str = include_str!("../xml_template/scpd.xml");
