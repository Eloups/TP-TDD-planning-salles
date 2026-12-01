use axum::{
    Router,
    routing::{get, post},
};

use crate::database::Database;
use crate::front;
use crate::handlers::{bookings, rooms};

/// Construit le router de l'application.
/// Séparé de `main` pour pouvoir le tester sans ouvrir de port
pub fn app(database: Database) -> Router {
    Router::new()
        .route("/salles", get(rooms::list_rooms).post(rooms::create_room))
        .route(
            "/salles/{id}",
            get(rooms::get_room)
                .put(rooms::update_room)
                .delete(rooms::delete_room),
        )
        .route(
            "/salles/{id}/reservations",
            get(bookings::list_room_bookings),
        )
        .route(
            "/reservations",
            post(bookings::create_booking).get(bookings::list_bookings_by_day),
        )
        .merge(front::routes())
        .with_state(database)
}
