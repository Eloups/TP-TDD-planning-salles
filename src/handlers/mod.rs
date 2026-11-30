//! HTTP layer: JSON DTOs, handlers and error -> HTTP response mapping.

pub mod bookings;
pub mod dto;
pub mod errors;
pub mod rooms;

#[cfg(test)]
pub mod test_utils;
