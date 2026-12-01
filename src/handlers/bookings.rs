use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};

use crate::database::Database;
use crate::handlers::dto::{BookingRequest, BookingResponse, DayQuery};
use crate::services::{booking_service, errors::ServiceError};

/// `POST /reservations`
pub async fn create_booking(
    State(database): State<Database>,
    Json(request): Json<BookingRequest>,
) -> Result<(StatusCode, Json<BookingResponse>), ServiceError> {
    let booking = booking_service::book(
        &database,
        request.room_id,
        request.start_at,
        request.end_at,
        request.nb_people,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(booking.into())))
}

/// `GET /reservations?date=YYYY-MM-DD`
pub async fn list_bookings_by_day(
    State(database): State<Database>,
    Query(query): Query<DayQuery>,
) -> Result<Json<Vec<BookingResponse>>, ServiceError> {
    let bookings = booking_service::list_by_day(&database, query.date).await?;
    Ok(Json(bookings.into_iter().map(Into::into).collect()))
}

/// `GET /salles/{id}/reservations`
pub async fn list_room_bookings(
    State(database): State<Database>,
    Path(room_id): Path<i64>,
) -> Result<Json<Vec<BookingResponse>>, ServiceError> {
    let bookings = booking_service::list_by_room(&database, room_id).await?;
    Ok(Json(bookings.into_iter().map(Into::into).collect()))
}

#[cfg(test)]
mod tests {
    use axum::{Router, http::Method};
    use serde_json::{Value, json};

    use crate::handlers::test_utils::{send, test_app};

    use super::*;

    /// Creates a room of capacity 10 through the API and returns its id
    async fn create_room(app: &Router) -> Value {
        let (_, room) = send(
            app,
            Method::POST,
            "/salles",
            Some(json!({ "name": "Salle A", "max_capacity": 10 })),
        )
        .await;
        room["id"].clone()
    }

    async fn book(app: &Router, room_id: &Value, start: &str, end: &str, nb_people: u32) -> (StatusCode, Value) {
        send(
            app,
            Method::POST,
            "/reservations",
            Some(json!({
                "room_id": room_id,
                "start_at": start,
                "end_at": end,
                "nb_people": nb_people
            })),
        )
        .await
    }

    #[tokio::test]
    async fn create_booking_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;

        let (status, body) = book(&app, &room_id, "2026-12-01T09:00:00", "2026-12-01T10:00:00", 4).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["room_id"], room_id);
        assert_eq!(body["start_at"], "2026-12-01T09:00:00");
        assert_eq!(body["end_at"], "2026-12-01T10:00:00");
        assert_eq!(body["nb_people"], 4);
    }

    #[tokio::test]
    async fn create_booking_unknown_room_test() {
        let (app, _) = test_app().await;

        let (status, _) = book(&app, &json!(42), "2026-12-01T09:00:00", "2026-12-01T10:00:00", 4).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn create_booking_too_many_people_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;

        let (status, _) = book(&app, &room_id, "2026-12-01T09:00:00", "2026-12-01T10:00:00", 11).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn create_booking_invalid_range_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;

        let (status, _) = book(&app, &room_id, "2026-12-01T10:00:00", "2026-12-01T09:00:00", 4).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn create_booking_room_already_booked_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;
        book(&app, &room_id, "2026-12-01T09:00:00", "2026-12-01T11:00:00", 4).await;

        let (status, body) = book(&app, &room_id, "2026-12-01T10:00:00", "2026-12-01T12:00:00", 4).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(
            body,
            json!({ "error": "The room is already booked on this time range" })
        );
    }

    #[tokio::test]
    async fn create_booking_invalid_json_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(
            &app,
            Method::POST,
            "/reservations",
            Some(json!({ "room_id": 1, "start_at": "pas une date" })),
        )
        .await;

        assert!(status.is_client_error());
    }

    #[tokio::test]
    async fn list_bookings_by_day_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;
        book(&app, &room_id, "2026-12-01T09:00:00", "2026-12-01T10:00:00", 4).await;
        book(&app, &room_id, "2026-12-02T09:00:00", "2026-12-02T10:00:00", 4).await;

        let (status, body) = send(&app, Method::GET, "/reservations?date=2026-12-01", None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.as_array().unwrap().len(), 1);
        assert_eq!(body[0]["start_at"], "2026-12-01T09:00:00");
    }

    #[tokio::test]
    async fn list_bookings_without_date_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::GET, "/reservations", None).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn list_bookings_invalid_date_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::GET, "/reservations?date=01-12-2026", None).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn list_room_bookings_test() {
        let (app, _) = test_app().await;
        let room_id = create_room(&app).await;
        book(&app, &room_id, "2026-12-01T14:00:00", "2026-12-01T15:00:00", 4).await;
        book(&app, &room_id, "2026-12-01T09:00:00", "2026-12-01T10:00:00", 4).await;

        let (status, body) = send(&app, Method::GET, &format!("/salles/{room_id}/reservations"), None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.as_array().unwrap().len(), 2);
        assert_eq!(body[0]["start_at"], "2026-12-01T09:00:00");
    }

    #[tokio::test]
    async fn list_unknown_room_bookings_test() {
        let (app, _) = test_app().await;

        let (status, _) = send(&app, Method::GET, "/salles/42/reservations", None).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
