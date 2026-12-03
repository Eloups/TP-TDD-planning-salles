use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::database::{booking_repository::BookingRecord, room_repository::RoomRecord};

/// Body of `POST /salles` and `PUT /salles/{id}`
#[derive(Debug, Deserialize)]
pub struct RoomRequest {
    pub name: String,
    pub max_capacity: u32,
}

/// A room returned by the API
#[derive(Debug, Serialize)]
pub struct RoomResponse {
    pub id: i64,
    pub name: String,
    pub max_capacity: u32,
}

impl From<RoomRecord> for RoomResponse {
    fn from(record: RoomRecord) -> Self {
        Self {
            id: record.id,
            name: record.room.get_name(),
            max_capacity: record.room.get_max_capacity().get(),
        }
    }
}

/// Body of `POST /reservations`
#[derive(Debug, Deserialize)]
pub struct BookingRequest {
    pub room_id: i64,
    pub start_at: NaiveDateTime,
    pub end_at: NaiveDateTime,
    pub nb_people: u32,
}

/// A booking returned by the API
#[derive(Debug, Serialize)]
pub struct BookingResponse {
    pub id: i64,
    pub room_id: i64,
    pub start_at: NaiveDateTime,
    pub end_at: NaiveDateTime,
    pub nb_people: u32,
}

impl From<BookingRecord> for BookingResponse {
    fn from(record: BookingRecord) -> Self {
        Self {
            id: record.id,
            room_id: record.room_id,
            start_at: record.start_at,
            end_at: record.end_at,
            nb_people: record.nb_people,
        }
    }
}

/// Query of `GET /reservations?date=YYYY-MM-DD`
#[derive(Debug, Deserialize)]
pub struct DayQuery {
    pub date: NaiveDate,
}
