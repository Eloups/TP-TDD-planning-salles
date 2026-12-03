use std::fmt::Display;

use crate::database::errors::DatabaseError;
use crate::entities::errors::{booking_error::BookingError, room_error::RoomError};

/// Error enum for the service layer (business rules + persistence)
#[derive(Debug)]
pub enum ServiceError {
    /// Invalid room data (empty name, capacity of 0...)
    Room(RoomError),
    /// Invalid booking data (too many people, invalid range...)
    Booking(BookingError),
    /// The requested room does not exist
    RoomNotFound,
    /// The requested booking does not exist
    BookingNotFound,
    /// The room is already booked on (part of) the requested range
    RoomAlreadyBooked,
    /// The new capacity is lower than the number of people of an existing booking
    CapacityBelowBookings,
    /// Unexpected persistence error
    Database(DatabaseError),
}

impl Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Room(error) => write!(f, "{error}"),
            Self::Booking(error) => write!(f, "{error}"),
            Self::RoomNotFound => write!(f, "Room not found"),
            Self::BookingNotFound => write!(f, "Booking not found"),
            Self::RoomAlreadyBooked => {
                write!(f, "The room is already booked on this time range")
            }
            Self::CapacityBelowBookings => write!(
                f,
                "The new capacity is lower than the number of people of an existing booking"
            ),
            Self::Database(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<RoomError> for ServiceError {
    fn from(value: RoomError) -> Self {
        Self::Room(value)
    }
}

impl From<BookingError> for ServiceError {
    fn from(value: BookingError) -> Self {
        Self::Booking(value)
    }
}

impl From<DatabaseError> for ServiceError {
    fn from(value: DatabaseError) -> Self {
        match value {
            // A booking referencing a missing room: same meaning as RoomNotFound
            DatabaseError::UnknownRoom => Self::RoomNotFound,
            // `NotFound` is ambiguous (room or booking?): services must map it
            // themselves, otherwise it ends up as an internal error.
            other => Self::Database(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::types::errors::positive_number_error::PositiveNumberError;

    #[test]
    fn room_error_to_string_test() {
        let error = ServiceError::Room(RoomError::EmptyNameError);

        assert_eq!(error.to_string(), "Name cannot be an empty string");
    }

    #[test]
    fn booking_error_to_string_test() {
        let error = ServiceError::Booking(BookingError::TooManyPeopleError);

        assert_eq!(
            error.to_string(),
            "Number of people can't exceed the room's max capacity"
        );
    }

    #[test]
    fn room_not_found_to_string_test() {
        assert_eq!(ServiceError::RoomNotFound.to_string(), "Room not found");
    }

    #[test]
    fn booking_not_found_to_string_test() {
        assert_eq!(
            ServiceError::BookingNotFound.to_string(),
            "Booking not found"
        );
    }

    #[test]
    fn room_already_booked_to_string_test() {
        assert_eq!(
            ServiceError::RoomAlreadyBooked.to_string(),
            "The room is already booked on this time range"
        );
    }

    #[test]
    fn capacity_below_bookings_to_string_test() {
        assert_eq!(
            ServiceError::CapacityBelowBookings.to_string(),
            "The new capacity is lower than the number of people of an existing booking"
        );
    }

    #[test]
    fn database_error_to_string_test() {
        let error = ServiceError::Database(DatabaseError::NotFound);

        assert_eq!(error.to_string(), "Entity not found.");
    }

    #[test]
    fn from_room_error_test() {
        let error = ServiceError::from(RoomError::PositiveNumberError(
            PositiveNumberError::NumberIsZero,
        ));

        assert!(matches!(
            error,
            ServiceError::Room(RoomError::PositiveNumberError(
                PositiveNumberError::NumberIsZero
            ))
        ));
    }

    #[test]
    fn from_booking_error_test() {
        let error = ServiceError::from(BookingError::StartDateError);

        assert!(matches!(
            error,
            ServiceError::Booking(BookingError::StartDateError)
        ));
    }

    #[test]
    fn from_unknown_room_database_error_test() {
        let error = ServiceError::from(DatabaseError::UnknownRoom);

        assert!(matches!(error, ServiceError::RoomNotFound));
    }

    #[test]
    fn from_other_database_error_test() {
        let error = ServiceError::from(DatabaseError::NotFound);

        assert!(matches!(
            error,
            ServiceError::Database(DatabaseError::NotFound)
        ));
    }
}
