use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::services::errors::ServiceError;

impl ServiceError {
    /// HTTP status code matching the error
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::Room(_) | Self::Booking(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::RoomNotFound | Self::BookingNotFound => StatusCode::NOT_FOUND,
            Self::RoomAlreadyBooked | Self::CapacityBelowBookings => StatusCode::CONFLICT,
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// Lets a handler return `Result<_, ServiceError>`:
/// the error becomes `{ "error": "<message>" }` with the matching status code.
impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let status = self.status_code();

        let message = match &self {
            // Internal details are logged, not sent to the client
            Self::Database(error) => {
                eprintln!("Database error : {error}");
                String::from("Internal server error")
            }
            other => other.to_string(),
        };

        (status, Json(json!({ "error": message }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::errors::DatabaseError;
    use crate::entities::errors::{booking_error::BookingError, room_error::RoomError};

    /// Converts the error into a response and returns (status, JSON body)
    async fn response_of(error: ServiceError) -> (StatusCode, serde_json::Value) {
        let response = error.into_response();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn room_error_is_unprocessable_entity_test() {
        let (status, body) = response_of(ServiceError::Room(RoomError::EmptyNameError)).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body, json!({ "error": "Name cannot be an empty string" }));
    }

    #[tokio::test]
    async fn booking_error_is_unprocessable_entity_test() {
        let (status, body) =
            response_of(ServiceError::Booking(BookingError::StartDateError)).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body,
            json!({ "error": "Start date cannot be after end date" })
        );
    }

    #[tokio::test]
    async fn room_not_found_is_not_found_test() {
        let (status, body) = response_of(ServiceError::RoomNotFound).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "Room not found" }));
    }

    #[tokio::test]
    async fn booking_not_found_is_not_found_test() {
        let (status, body) = response_of(ServiceError::BookingNotFound).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "Booking not found" }));
    }

    #[tokio::test]
    async fn room_already_booked_is_conflict_test() {
        let (status, body) = response_of(ServiceError::RoomAlreadyBooked).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(
            body,
            json!({ "error": "The room is already booked on this time range" })
        );
    }

    #[tokio::test]
    async fn capacity_below_bookings_is_conflict_test() {
        let (status, _) = response_of(ServiceError::CapacityBelowBookings).await;

        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn database_error_is_internal_error_without_details_test() {
        let (status, body) = response_of(ServiceError::Database(DatabaseError::InvalidData(
            String::from("secret detail"),
        )))
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "Internal server error" }));
    }
}
