use crate::database::{Database, errors::DatabaseError, room_repository::RoomRecord};
use crate::entities::room::Room;
use crate::services::errors::ServiceError;

/// Creates a room
pub async fn create(
    database: &Database,
    name: String,
    max_capacity: u32,
) -> Result<RoomRecord, ServiceError> {
    let room = Room::new(name, max_capacity)?;
    Ok(database.rooms().insert(&room).await?)
}

/// Gets a room by id
pub async fn get(database: &Database, id: i64) -> Result<RoomRecord, ServiceError> {
    database
        .rooms()
        .find_by_id(id)
        .await?
        .ok_or(ServiceError::RoomNotFound)
}

/// Lists every room
pub async fn list(database: &Database) -> Result<Vec<RoomRecord>, ServiceError> {
    Ok(database.rooms().find_all().await?)
}

/// Updates a room, refused if the new capacity is below an existing booking
pub async fn update(
    database: &Database,
    id: i64,
    name: String,
    max_capacity: u32,
) -> Result<RoomRecord, ServiceError> {
    let room = Room::new(name, max_capacity)?;
    get(database, id).await?;

    let bookings = database.bookings().find_by_room(id).await?;
    if bookings
        .iter()
        .any(|booking| booking.nb_people > max_capacity)
    {
        return Err(ServiceError::CapacityBelowBookings);
    }

    database
        .rooms()
        .update(id, &room)
        .await
        .map_err(room_not_found)
}

/// Deletes a room and its bookings
pub async fn delete(database: &Database, id: i64) -> Result<(), ServiceError> {
    database.rooms().delete(id).await.map_err(room_not_found)
}

fn room_not_found(error: DatabaseError) -> ServiceError {
    match error {
        DatabaseError::NotFound => ServiceError::RoomNotFound,
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::errors::room_error::RoomError;
    use chrono::NaiveDateTime;

    async fn database() -> Database {
        Database::in_memory().await.unwrap()
    }

    fn dt(value: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M").unwrap()
    }

    #[tokio::test]
    async fn create_room_test() {
        let database = database().await;

        let record = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();

        assert_eq!(record.room.get_name(), "Salle A");
        assert_eq!(record.room.get_max_capacity().get(), 10);
    }

    #[tokio::test]
    async fn create_room_with_empty_name_failure_test() {
        let database = database().await;

        let result = create(&database, String::new(), 10).await;

        assert!(matches!(
            result,
            Err(ServiceError::Room(RoomError::EmptyNameError))
        ));
    }

    #[tokio::test]
    async fn create_room_with_zero_capacity_failure_test() {
        let database = database().await;

        let result = create(&database, String::from("Salle A"), 0).await;

        assert!(matches!(
            result,
            Err(ServiceError::Room(RoomError::PositiveNumberError(_)))
        ));
    }

    #[tokio::test]
    async fn get_room_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();

        let found = get(&database, created.id).await.unwrap();

        assert_eq!(found, created);
    }

    #[tokio::test]
    async fn get_unknown_room_failure_test() {
        let database = database().await;

        let result = get(&database, 42).await;

        assert!(matches!(result, Err(ServiceError::RoomNotFound)));
    }

    #[tokio::test]
    async fn list_rooms_test() {
        let database = database().await;
        let first = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();
        let second = create(&database, String::from("Salle B"), 5).await.unwrap();

        let rooms = list(&database).await.unwrap();

        assert_eq!(rooms, vec![first, second]);
    }

    #[tokio::test]
    async fn update_room_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();

        let updated = update(&database, created.id, String::from("Salle B"), 20)
            .await
            .unwrap();

        assert_eq!(updated.room.get_name(), "Salle B");
        assert_eq!(get(&database, created.id).await.unwrap(), updated);
    }

    #[tokio::test]
    async fn update_unknown_room_failure_test() {
        let database = database().await;

        let result = update(&database, 42, String::from("Salle A"), 10).await;

        assert!(matches!(result, Err(ServiceError::RoomNotFound)));
    }

    #[tokio::test]
    async fn update_room_with_invalid_data_failure_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();

        let result = update(&database, created.id, String::new(), 10).await;

        assert!(matches!(
            result,
            Err(ServiceError::Room(RoomError::EmptyNameError))
        ));
    }

    #[tokio::test]
    async fn update_room_capacity_below_booking_failure_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();
        database
            .bookings()
            .insert(
                created.id,
                dt("2026-12-01 09:00"),
                dt("2026-12-01 10:00"),
                8,
            )
            .await
            .unwrap();

        let result = update(&database, created.id, String::from("Salle A"), 7).await;

        assert!(matches!(result, Err(ServiceError::CapacityBelowBookings)));
    }

    #[tokio::test]
    async fn update_room_capacity_equal_to_booking_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();
        database
            .bookings()
            .insert(
                created.id,
                dt("2026-12-01 09:00"),
                dt("2026-12-01 10:00"),
                8,
            )
            .await
            .unwrap();

        let result = update(&database, created.id, String::from("Salle A"), 8).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn delete_room_test() {
        let database = database().await;
        let created = create(&database, String::from("Salle A"), 10)
            .await
            .unwrap();

        delete(&database, created.id).await.unwrap();

        assert!(matches!(
            get(&database, created.id).await,
            Err(ServiceError::RoomNotFound)
        ));
    }

    #[tokio::test]
    async fn delete_unknown_room_failure_test() {
        let database = database().await;

        let result = delete(&database, 42).await;

        assert!(matches!(result, Err(ServiceError::RoomNotFound)));
    }
}
