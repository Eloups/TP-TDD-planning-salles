use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::database::Database;
use crate::handlers::dto::{RoomRequest, RoomResponse};
use crate::services::{errors::ServiceError, room_service};

/// `POST /salles`
pub async fn create_room(
    State(database): State<Database>,
    Json(request): Json<RoomRequest>,
) -> Result<(StatusCode, Json<RoomResponse>), ServiceError> {
    let room = room_service::create(&database, request.name, request.max_capacity).await?;
    Ok((StatusCode::CREATED, Json(room.into())))
}

/// `GET /salles`
pub async fn list_rooms(
    State(database): State<Database>,
) -> Result<Json<Vec<RoomResponse>>, ServiceError> {
    let rooms = room_service::list(&database).await?;
    Ok(Json(rooms.into_iter().map(Into::into).collect()))
}

/// `GET /salles/{id}`
pub async fn get_room(
    State(database): State<Database>,
    Path(id): Path<i64>,
) -> Result<Json<RoomResponse>, ServiceError> {
    let room = room_service::get(&database, id).await?;
    Ok(Json(room.into()))
}

/// `PUT /salles/{id}`
pub async fn update_room(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(request): Json<RoomRequest>,
) -> Result<Json<RoomResponse>, ServiceError> {
    let room = room_service::update(&database, id, request.name, request.max_capacity).await?;
    Ok(Json(room.into()))
}

/// `DELETE /salles/{id}`
pub async fn delete_room(
    State(database): State<Database>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ServiceError> {
    room_service::delete(&database, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use serde_json::{Value, json};

    use crate::handlers::test_utils::{send, test_app};

    use super::*;

    #[tokio::test]
    async fn create_room_test() {
        let (app, _) = test_app().await;

        let (status, body) = send(
            &app,
            Method::POST,
            "/salles",
            Some(json!({ "name": "Salle A", "max_capacity": 10 })),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["name"], "Salle A");
        assert_eq!(body["max_capacity"], 10);
        assert!(body["id"].is_i64());
    }

    #[tokio::test]
    async fn create_invalid_room_test() {
        let (app, _) = test_app().await;

        let (status, body) = send(
            &app,
            Method::POST,
            "/salles",
            Some(json!({ "name": "", "max_capacity": 10 })),
        )
        .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body, json!({ "error": "Name cannot be an empty string" }));
    }

    #[tokio::test]
    async fn list_rooms_test() {
        let (app, _) = test_app().await;
        send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle A", "max_capacity": 10 }))).await;
        send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle B", "max_capacity": 5 }))).await;

        let (status, body) = send(&app, Method::GET, "/salles", None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.as_array().unwrap().len(), 2);
        assert_eq!(body[1]["name"], "Salle B");
    }

    #[tokio::test]
    async fn get_room_test() {
        let (app, _) = test_app().await;
        let (_, created) = send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle A", "max_capacity": 10 }))).await;

        let (status, body) = send(&app, Method::GET, &format!("/salles/{}", created["id"]), None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, created);
    }

    #[tokio::test]
    async fn get_unknown_room_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::GET, "/salles/42", None).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_room_test() {
        let (app, _) = test_app().await;
        let (_, created) = send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle A", "max_capacity": 10 }))).await;

        let (status, body) = send(
            &app,
            Method::PUT,
            &format!("/salles/{}", created["id"]),
            Some(json!({ "name": "Salle B", "max_capacity": 20 })),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["name"], "Salle B");
        assert_eq!(body["max_capacity"], 20);
    }

    #[tokio::test]
    async fn update_unknown_room_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(
            &app,
            Method::PUT,
            "/salles/42",
            Some(json!({ "name": "Salle B", "max_capacity": 20 })),
        )
        .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_room_capacity_below_booking_test() {
        let (app, _) = test_app().await;
        let (_, created) = send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle A", "max_capacity": 10 }))).await;
        send(
            &app,
            Method::POST,
            "/reservations",
            Some(json!({
                "room_id": created["id"],
                "start_at": "2026-12-01T09:00:00",
                "end_at": "2026-12-01T10:00:00",
                "nb_people": 8
            })),
        )
        .await;

        let (status, _) = send(
            &app,
            Method::PUT,
            &format!("/salles/{}", created["id"]),
            Some(json!({ "name": "Salle A", "max_capacity": 5 })),
        )
        .await;

        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn delete_room_test() {
        let (app, _) = test_app().await;
        let (_, created) = send(&app, Method::POST, "/salles", Some(json!({ "name": "Salle A", "max_capacity": 10 }))).await;
        let uri = format!("/salles/{}", created["id"]);

        let (status, body) = send(&app, Method::DELETE, &uri, None).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
        assert_eq!(send(&app, Method::GET, &uri, None).await.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn delete_unknown_room_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::DELETE, "/salles/42", None).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
