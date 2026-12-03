//! Helpers to test the router without opening a port.
//!
//! ```ignore
//! let (app, database) = test_app().await;
//! let (status, body) = send(&app, Method::POST, "/salles", Some(json!({ "name": "A", "max_capacity": 4 }))).await;
//! assert_eq!(status, StatusCode::CREATED);
//! ```

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use serde_json::Value;
use tower::ServiceExt;

use crate::database::Database;
use crate::router::app;

/// Router backed by a fresh in-memory database.
/// The returned `Database` shares the same pool, so a test can
/// prepare or check data directly.
pub async fn test_app() -> (Router, Database) {
    let database = Database::in_memory().await.unwrap();
    (app(database.clone()), database)
}

/// Sends a request to the router and returns (status, body).
/// The body is `Value::Null` when empty, the parsed JSON when possible,
/// and `Value::String` otherwise (e.g. axum's plain-text rejections).
pub async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(json) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string())),
        None => builder.body(Body::empty()),
    }
    .unwrap();

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();

    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };

    (status, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn send_returns_status_and_empty_body_test() {
        let (app, database) = test_app().await;

        let room = crate::services::room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (status, body) = send(&app, Method::DELETE, &format!("/salles/{}", room.id), None).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
    }

    #[tokio::test]
    async fn send_unknown_route_returns_not_found_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::GET, "/unknown", None).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn send_with_json_body_test() {
        let (app, _) = test_app().await;

        let (status, body) = send(
            &app,
            Method::POST,
            "/salles",
            Some(serde_json::json!({ "name": "Salle A", "max_capacity": 4 })),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["name"], "Salle A");
    }
}
