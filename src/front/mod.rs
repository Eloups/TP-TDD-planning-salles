//! HTML front (no JavaScript): pages rendered by the server, HTML forms posting to `/ui/...`

mod views;

use axum::{
    Form, Router,
    extract::{Path, Query, State},
    http::header,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use chrono::{Local, NaiveDate, NaiveDateTime};
use serde::Deserialize;

use crate::database::Database;
use crate::entities::errors::{booking_error::BookingError, room_error::RoomError};
use crate::services::{booking_service, errors::ServiceError, room_service};
use views::Flash;

/// Routes of the HTML front
pub fn routes() -> Router<Database> {
    Router::new()
        .route("/", get(home))
        .route("/style.css", get(style))
        .route("/ui/salles", post(create_room))
        .route("/ui/salles/{id}", get(room_page))
        .route("/ui/salles/{id}/modifier", post(update_room))
        .route("/ui/salles/{id}/supprimer", post(delete_room))
        .route("/ui/reservations", post(create_booking))
}

#[derive(Deserialize)]
struct FlashQuery {
    msg: Option<String>,
    err: Option<String>,
}

impl FlashQuery {
    fn flash(&self) -> Flash {
        match (&self.err, &self.msg) {
            (Some(error), _) => Flash::Error(error.clone()),
            (None, Some(message)) => Flash::Success(message.clone()),
            (None, None) => Flash::None,
        }
    }
}

#[derive(Deserialize)]
struct HomeQuery {
    date: Option<String>,
    #[serde(flatten)]
    flash: FlashQuery,
}

#[derive(Deserialize)]
struct RoomForm {
    name: String,
    max_capacity: String,
}

#[derive(Deserialize)]
struct BookingForm {
    room_id: String,
    start_at: String,
    end_at: String,
    nb_people: String,
}

async fn style() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("style.css"),
    )
}

async fn home(State(database): State<Database>, Query(query): Query<HomeQuery>) -> Response {
    let mut flash = query.flash.flash();
    let day = match query.date.as_deref().filter(|date| !date.is_empty()) {
        Some(date) => NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap_or_else(|_| {
            flash = Flash::Error(String::from("Date invalide."));
            Local::now().date_naive()
        }),
        None => Local::now().date_naive(),
    };

    let data = async {
        let rooms = room_service::list(&database).await?;
        let bookings = booking_service::list_by_day(&database, day).await?;
        Ok::<_, ServiceError>((rooms, bookings))
    };

    match data.await {
        Ok((rooms, bookings)) => Html(views::home_page(&rooms, day, &bookings, &flash)).into_response(),
        Err(error) => error.into_response(),
    }
}

async fn room_page(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Query(query): Query<FlashQuery>,
) -> Response {
    let room = match room_service::get(&database, id).await {
        Ok(room) => room,
        Err(error) => return redirect_error("/", &error).into_response(),
    };

    match booking_service::list_by_room(&database, id).await {
        Ok(bookings) => Html(views::room_page(&room, &bookings, &query.flash())).into_response(),
        Err(error) => redirect_error("/", &error).into_response(),
    }
}

async fn create_room(State(database): State<Database>, Form(form): Form<RoomForm>) -> Redirect {
    let max_capacity = match parse_number(&form.max_capacity, "La capacité") {
        Ok(value) => value,
        Err(message) => return redirect_with("/", "err", &message),
    };

    match room_service::create(&database, form.name, max_capacity).await {
        Ok(room) => redirect_with(
            "/",
            "msg",
            &format!("Salle « {} » créée.", room.room.get_name()),
        ),
        Err(error) => redirect_error("/", &error),
    }
}

async fn update_room(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Form(form): Form<RoomForm>,
) -> Redirect {
    let page = format!("/ui/salles/{id}");
    let max_capacity = match parse_number(&form.max_capacity, "La capacité") {
        Ok(value) => value,
        Err(message) => return redirect_with(&page, "err", &message),
    };

    match room_service::update(&database, id, form.name, max_capacity).await {
        Ok(_) => redirect_with(&page, "msg", "Salle modifiée."),
        Err(ServiceError::RoomNotFound) => redirect_error("/", &ServiceError::RoomNotFound),
        Err(error) => redirect_error(&page, &error),
    }
}

async fn delete_room(State(database): State<Database>, Path(id): Path<i64>) -> Redirect {
    match room_service::delete(&database, id).await {
        Ok(()) => redirect_with("/", "msg", "Salle supprimée."),
        Err(error) => redirect_error("/", &error),
    }
}

async fn create_booking(
    State(database): State<Database>,
    Form(form): Form<BookingForm>,
) -> Redirect {
    let parsed = (|| {
        Ok::<_, String>((
            form.room_id
                .trim()
                .parse::<i64>()
                .map_err(|_| String::from("Choisissez une salle."))?,
            parse_datetime(&form.start_at, "La date de début")?,
            parse_datetime(&form.end_at, "La date de fin")?,
            parse_number(&form.nb_people, "Le nombre de personnes")?,
        ))
    })();
    let (room_id, start_at, end_at, nb_people) = match parsed {
        Ok(values) => values,
        Err(message) => return redirect_with("/", "err", &message),
    };

    match booking_service::book(&database, room_id, start_at, end_at, nb_people).await {
        Ok(booking) => Redirect::to(&format!(
            "/?date={}&msg={}",
            booking.start_at.format("%Y-%m-%d"),
            encode("Réservation enregistrée.")
        )),
        Err(error) => redirect_error("/", &error),
    }
}

fn parse_number(value: &str, field: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{field} doit être un nombre entier positif."))
}

/// Parses the value of an `<input type="datetime-local">`
fn parse_datetime(value: &str, field: &str) -> Result<NaiveDateTime, String> {
    let value = value.trim();
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S"))
        .map_err(|_| format!("{field} est manquante ou invalide."))
}

/// Percent-encodes a query string value
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn redirect_with(page: &str, key: &str, message: &str) -> Redirect {
    Redirect::to(&format!("{page}?{key}={}", encode(message)))
}

fn redirect_error(page: &str, error: &ServiceError) -> Redirect {
    redirect_with(page, "err", &error_message(error))
}

/// User-facing (French) message of a service error
fn error_message(error: &ServiceError) -> String {
    let message = match error {
        ServiceError::Room(RoomError::EmptyNameError) => "Le nom de la salle ne peut pas être vide.",
        ServiceError::Room(RoomError::PositiveNumberError(_)) => {
            "La capacité doit être supérieure à 0."
        }
        ServiceError::Booking(BookingError::PositiveNumberError(_)) => {
            "Le nombre de personnes doit être supérieur à 0."
        }
        ServiceError::Booking(BookingError::TooManyPeopleError) => {
            "Trop de personnes pour la capacité de la salle."
        }
        ServiceError::Booking(BookingError::StartDateError) => {
            "La date de début doit être avant la date de fin."
        }
        ServiceError::Booking(BookingError::DurationError) => {
            "La date de fin doit être après la date de début."
        }
        ServiceError::RoomNotFound => "Salle introuvable.",
        ServiceError::BookingNotFound => "Réservation introuvable.",
        ServiceError::RoomAlreadyBooked => "La salle est déjà réservée sur ce créneau.",
        ServiceError::CapacityBelowBookings => {
            "Capacité trop faible : une réservation existante compte plus de personnes."
        }
        ServiceError::Database(database_error) => {
            eprintln!("Database error : {database_error}");
            "Erreur interne, réessayez."
        }
    };
    String::from(message)
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use super::*;
    use crate::handlers::test_utils::test_app;

    async fn get_page(app: &Router, uri: &str) -> (StatusCode, String) {
        let response = app
            .clone()
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// Posts an urlencoded form and returns (status, Location header)
    async fn post_form(app: &Router, uri: &str, body: &str) -> (StatusCode, String) {
        let request = Request::post(uri)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let location = response
            .headers()
            .get(header::LOCATION)
            .map(|value| value.to_str().unwrap().to_string())
            .unwrap_or_default();
        (response.status(), location)
    }

    #[test]
    fn encode_test() {
        assert_eq!(encode("Salle « A » ok-1"), "Salle%20%C2%AB%20A%20%C2%BB%20ok-1");
    }

    #[test]
    fn parse_datetime_local_input_test() {
        let value = parse_datetime("2026-12-01T09:30", "Début").unwrap();

        assert_eq!(value.format("%Y-%m-%d %H:%M").to_string(), "2026-12-01 09:30");
    }

    #[test]
    fn parse_empty_datetime_failure_test() {
        assert_eq!(
            parse_datetime("", "La date de début"),
            Err(String::from("La date de début est manquante ou invalide."))
        );
    }

    #[test]
    fn parse_number_failure_test() {
        assert_eq!(
            parse_number("abc", "La capacité"),
            Err(String::from("La capacité doit être un nombre entier positif."))
        );
    }

    #[tokio::test]
    async fn style_is_served_as_css_test() {
        let (app, _) = test_app().await;

        let response = app
            .oneshot(Request::get("/style.css").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/css; charset=utf-8"
        );
    }

    #[tokio::test]
    async fn home_page_lists_rooms_with_escaped_names_test() {
        let (app, database) = test_app().await;
        room_service::create(&database, String::from("<b>Salle</b>"), 4)
            .await
            .unwrap();

        let (status, html) = get_page(&app, "/").await;

        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("&lt;b&gt;Salle&lt;/b&gt;"));
        assert!(!html.contains("<b>Salle</b>"));
    }

    #[tokio::test]
    async fn home_page_shows_bookings_of_the_day_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();
        booking_service::book(
            &database,
            room.id,
            parse_datetime("2026-12-01T09:00", "").unwrap(),
            parse_datetime("2026-12-01T10:00", "").unwrap(),
            3,
        )
        .await
        .unwrap();

        let (_, html) = get_page(&app, "/?date=2026-12-01").await;

        assert!(html.contains("Réservations du 01/12/2026"));
        assert!(html.contains("01/12/2026 09:00"));
    }

    #[tokio::test]
    async fn home_page_with_invalid_date_test() {
        let (app, _) = test_app().await;

        let (status, html) = get_page(&app, "/?date=demain").await;

        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("Date invalide."));
    }

    #[tokio::test]
    async fn create_room_form_test() {
        let (app, database) = test_app().await;

        let (status, location) = post_form(&app, "/ui/salles", "name=Salle+A&max_capacity=4").await;

        assert_eq!(status, StatusCode::SEE_OTHER);
        assert!(location.starts_with("/?msg="));
        assert_eq!(room_service::list(&database).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn create_room_form_with_zero_capacity_test() {
        let (app, _) = test_app().await;

        let (_, location) = post_form(&app, "/ui/salles", "name=Salle+A&max_capacity=0").await;

        assert_eq!(
            location,
            format!("/?err={}", encode("La capacité doit être supérieure à 0."))
        );
    }

    #[tokio::test]
    async fn create_room_form_with_text_capacity_test() {
        let (app, _) = test_app().await;

        let (_, location) = post_form(&app, "/ui/salles", "name=Salle+A&max_capacity=").await;

        assert!(location.starts_with("/?err="));
    }

    #[tokio::test]
    async fn room_page_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (status, html) = get_page(&app, &format!("/ui/salles/{}", room.id)).await;

        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("<h1>Salle A</h1>"));
    }

    #[tokio::test]
    async fn unknown_room_page_redirects_test() {
        let (app, _) = test_app().await;

        let response = app
            .oneshot(Request::get("/ui/salles/42").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()[header::LOCATION],
            format!("/?err={}", encode("Salle introuvable.")).as_str()
        );
    }

    #[tokio::test]
    async fn update_room_form_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (_, location) = post_form(
            &app,
            &format!("/ui/salles/{}/modifier", room.id),
            "name=Salle+B&max_capacity=8",
        )
        .await;

        assert!(location.starts_with(&format!("/ui/salles/{}?msg=", room.id)));
        let updated = room_service::get(&database, room.id).await.unwrap();
        assert_eq!(updated.room.get_name(), "Salle B");
    }

    #[tokio::test]
    async fn delete_room_form_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (_, location) = post_form(&app, &format!("/ui/salles/{}/supprimer", room.id), "").await;

        assert!(location.starts_with("/?msg="));
        assert!(room_service::list(&database).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn create_booking_form_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (_, location) = post_form(
            &app,
            "/ui/reservations",
            &format!(
                "room_id={}&start_at=2026-12-01T09%3A00&end_at=2026-12-01T10%3A00&nb_people=3",
                room.id
            ),
        )
        .await;

        assert!(location.starts_with("/?date=2026-12-01&msg="));
    }

    #[tokio::test]
    async fn create_overlapping_booking_form_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();
        let body = format!(
            "room_id={}&start_at=2026-12-01T09%3A00&end_at=2026-12-01T10%3A00&nb_people=3",
            room.id
        );
        post_form(&app, "/ui/reservations", &body).await;

        let (_, location) = post_form(&app, "/ui/reservations", &body).await;

        assert_eq!(
            location,
            format!("/?err={}", encode("La salle est déjà réservée sur ce créneau."))
        );
    }

    #[tokio::test]
    async fn create_booking_form_without_dates_test() {
        let (app, database) = test_app().await;
        let room = room_service::create(&database, String::from("Salle A"), 4)
            .await
            .unwrap();

        let (_, location) = post_form(
            &app,
            "/ui/reservations",
            &format!("room_id={}&start_at=&end_at=&nb_people=3", room.id),
        )
        .await;

        assert_eq!(
            location,
            format!("/?err={}", encode("La date de début est manquante ou invalide."))
        );
    }
}
