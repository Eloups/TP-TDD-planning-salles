use chrono::{NaiveDate, NaiveDateTime};

use crate::database::{Database, booking_repository::BookingRecord};
use crate::entities::booking::Booking;
use crate::services::{errors::ServiceError, room_service};

/// Books a room if it exists, can host everyone and is free on the range
pub async fn book(
    database: &Database,
    room_id: i64,
    start_at: NaiveDateTime,
    end_at: NaiveDateTime,
    nb_people: u32,
) -> Result<BookingRecord, ServiceError> {
    let room = room_service::get(database, room_id).await?;
    Booking::new(start_at, end_at, nb_people, room.room)?;

    let overlapping = database
        .bookings()
        .find_overlapping(room_id, start_at, end_at)
        .await?;
    if !overlapping.is_empty() {
        return Err(ServiceError::RoomAlreadyBooked);
    }

    Ok(database
        .bookings()
        .insert(room_id, start_at, end_at, nb_people)
        .await?)
}

/// Lists the bookings covering at least part of `day`
pub async fn list_by_day(
    database: &Database,
    day: NaiveDate,
) -> Result<Vec<BookingRecord>, ServiceError> {
    Ok(database.bookings().find_by_day(day).await?)
}

/// Lists the bookings of a room
pub async fn list_by_room(
    database: &Database,
    room_id: i64,
) -> Result<Vec<BookingRecord>, ServiceError> {
    room_service::get(database, room_id).await?;
    Ok(database.bookings().find_by_room(room_id).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::errors::booking_error::BookingError;

    fn dt(value: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M").unwrap()
    }

    fn day(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    /// Database with one room of capacity 10, returns (database, room id)
    async fn setup() -> (Database, i64) {
        let database = Database::in_memory().await.unwrap();
        let room = room_service::create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();
        (database, room.id)
    }

    #[tokio::test]
    async fn book_free_room_test() {
        let (database, room_id) = setup().await;

        let booking = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4)
            .await
            .unwrap();

        assert_eq!(booking.room_id, room_id);
        assert_eq!(booking.nb_people, 4);
    }

    #[tokio::test]
    async fn book_unknown_room_failure_test() {
        let (database, _) = setup().await;

        let result = book(&database, 42, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4).await;

        assert!(matches!(result, Err(ServiceError::RoomNotFound)));
    }

    #[tokio::test]
    async fn book_too_many_people_failure_test() {
        let (database, room_id) = setup().await;

        let result = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 11).await;

        assert!(matches!(
            result,
            Err(ServiceError::Booking(BookingError::TooManyPeopleError))
        ));
    }

    #[tokio::test]
    async fn book_exactly_max_capacity_test() {
        let (database, room_id) = setup().await;

        let result = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 10).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn book_start_after_end_failure_test() {
        let (database, room_id) = setup().await;

        let result = book(&database, room_id, dt("2026-12-01 10:00"), dt("2026-12-01 09:00"), 4).await;

        assert!(matches!(
            result,
            Err(ServiceError::Booking(BookingError::StartDateError))
        ));
    }

    #[tokio::test]
    async fn book_start_equal_end_failure_test() {
        let (database, room_id) = setup().await;

        let result = book(&database, room_id, dt("2026-12-01 10:00"), dt("2026-12-01 10:00"), 4).await;

        assert!(matches!(
            result,
            Err(ServiceError::Booking(BookingError::DurationError))
        ));
    }

    #[tokio::test]
    async fn book_overlapping_range_failure_test() {
        let (database, room_id) = setup().await;
        book(&database, room_id, dt("2026-12-01 10:00"), dt("2026-12-01 12:00"), 4)
            .await
            .unwrap();

        let ranges = [
            ("2026-12-01 09:00", "2026-12-01 11:00"),
            ("2026-12-01 11:00", "2026-12-01 13:00"),
            ("2026-12-01 10:30", "2026-12-01 11:30"),
            ("2026-12-01 09:00", "2026-12-01 13:00"),
            ("2026-12-01 10:00", "2026-12-01 12:00"),
        ];

        for (start, end) in ranges {
            let result = book(&database, room_id, dt(start), dt(end), 4).await;
            assert!(
                matches!(result, Err(ServiceError::RoomAlreadyBooked)),
                "{start} -> {end}"
            );
        }
    }

    #[tokio::test]
    async fn book_adjacent_ranges_test() {
        let (database, room_id) = setup().await;
        book(&database, room_id, dt("2026-12-01 10:00"), dt("2026-12-01 12:00"), 4)
            .await
            .unwrap();

        let before = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4).await;
        let after = book(&database, room_id, dt("2026-12-01 12:00"), dt("2026-12-01 13:00"), 4).await;

        assert!(before.is_ok());
        assert!(after.is_ok());
    }

    #[tokio::test]
    async fn book_same_range_in_another_room_test() {
        let (database, room_id) = setup().await;
        let other_room = room_service::create(&database, String::from("Salle B"), 5)
            .await
            .unwrap();
        book(&database, room_id, dt("2026-12-01 10:00"), dt("2026-12-01 12:00"), 4)
            .await
            .unwrap();

        let result = book(&database, other_room.id, dt("2026-12-01 10:00"), dt("2026-12-01 12:00"), 4).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn list_by_day_test() {
        let (database, room_id) = setup().await;
        let same_day = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4)
            .await
            .unwrap();
        book(&database, room_id, dt("2026-12-02 09:00"), dt("2026-12-02 10:00"), 4)
            .await
            .unwrap();

        let bookings = list_by_day(&database, day("2026-12-01")).await.unwrap();

        assert_eq!(bookings, vec![same_day]);
    }

    #[tokio::test]
    async fn list_by_day_without_booking_test() {
        let (database, _) = setup().await;

        let bookings = list_by_day(&database, day("2026-12-01")).await.unwrap();

        assert!(bookings.is_empty());
    }

    #[tokio::test]
    async fn list_by_room_test() {
        let (database, room_id) = setup().await;
        let other_room = room_service::create(&database, String::from("Salle B"), 5)
            .await
            .unwrap();
        let afternoon = book(&database, room_id, dt("2026-12-01 14:00"), dt("2026-12-01 15:00"), 4)
            .await
            .unwrap();
        let morning = book(&database, room_id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4)
            .await
            .unwrap();
        book(&database, other_room.id, dt("2026-12-01 09:00"), dt("2026-12-01 10:00"), 4)
            .await
            .unwrap();

        let bookings = list_by_room(&database, room_id).await.unwrap();

        assert_eq!(bookings, vec![morning, afternoon]);
    }

    #[tokio::test]
    async fn list_by_unknown_room_failure_test() {
        let (database, _) = setup().await;

        let result = list_by_room(&database, 42).await;

        assert!(matches!(result, Err(ServiceError::RoomNotFound)));
    }
}
