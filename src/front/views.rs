use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};

use crate::database::{booking_repository::BookingRecord, room_repository::RoomRecord};

/// Flash message shown at the top of a page
pub enum Flash {
    None,
    Success(String),
    Error(String),
}

/// Escapes user data before putting it in the HTML
pub fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn format_datetime(value: NaiveDateTime) -> String {
    value.format("%d/%m/%Y %H:%M").to_string()
}

fn layout(title: &str, flash: &Flash, content: &str) -> String {
    let flash = match flash {
        Flash::None => String::new(),
        Flash::Success(message) => {
            format!(r#"<p class="flash flash-success">{}</p>"#, escape(message))
        }
        Flash::Error(message) => {
            format!(r#"<p class="flash flash-error">{}</p>"#, escape(message))
        }
    };

    format!(
        r#"<!doctype html>
<html lang="fr">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} · Réservation de salles</title>
  <link rel="stylesheet" href="/style.css">
</head>
<body>
  <header class="topbar">
    <a class="brand" href="/">Réservation de salles</a>
    <span class="topbar-note">API JSON : <code>/salles</code> · <code>/reservations</code></span>
  </header>
  <main class="page">
    {flash}
    {content}
  </main>
</body>
</html>"#,
        title = escape(title),
    )
}

fn room_form(action: &str, name: &str, max_capacity: &str, submit: &str) -> String {
    format!(
        r#"<form class="form" method="post" action="{action}">
  <label>Nom<input type="text" name="name" value="{name}" placeholder="Salle Turing"></label>
  <label>Capacité<input type="number" name="max_capacity" value="{max_capacity}" placeholder="10"></label>
  <button type="submit">{submit}</button>
</form>"#,
        name = escape(name),
        max_capacity = escape(max_capacity),
    )
}

fn bookings_table(bookings: &[BookingRecord], room_names: Option<&HashMap<i64, String>>) -> String {
    if bookings.is_empty() {
        return String::from(r#"<p class="empty">Aucune réservation.</p>"#);
    }

    let room_header = if room_names.is_some() { "<th>Salle</th>" } else { "" };
    let rows: String = bookings
        .iter()
        .map(|booking| {
            let room_cell = match room_names {
                Some(names) => {
                    let name = names
                        .get(&booking.room_id)
                        .map(String::as_str)
                        .unwrap_or("?");
                    format!(
                        r#"<td><a href="/ui/salles/{}">{}</a></td>"#,
                        booking.room_id,
                        escape(name)
                    )
                }
                None => String::new(),
            };
            format!(
                "<tr>{room_cell}<td>{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
                format_datetime(booking.start_at),
                format_datetime(booking.end_at),
                booking.nb_people
            )
        })
        .collect();

    format!(
        r#"<div class="table-wrap"><table>
  <thead><tr>{room_header}<th>Début</th><th>Fin</th><th class="num">Personnes</th></tr></thead>
  <tbody>{rows}</tbody>
</table></div>"#
    )
}

/// Home page: rooms, booking form and bookings of a day
pub fn home_page(
    rooms: &[RoomRecord],
    day: NaiveDate,
    day_bookings: &[BookingRecord],
    flash: &Flash,
) -> String {
    let rooms_table = if rooms.is_empty() {
        String::from(r#"<p class="empty">Aucune salle pour l'instant.</p>"#)
    } else {
        let rows: String = rooms
            .iter()
            .map(|record| {
                format!(
                    r#"<tr>
  <td><a href="/ui/salles/{id}">{name}</a></td>
  <td class="num">{capacity}</td>
  <td>
    <div class="actions">
      <a class="button button-small button-ghost" href="/ui/salles/{id}">Modifier</a>
      <form method="post" action="/ui/salles/{id}/supprimer"><button class="button-small button-danger" type="submit">Supprimer</button></form>
    </div>
  </td>
</tr>"#,
                    id = record.id,
                    name = escape(&record.room.get_name()),
                    capacity = record.room.get_max_capacity().get(),
                )
            })
            .collect();
        format!(
            r#"<div class="table-wrap"><table>
  <thead><tr><th>Nom</th><th class="num">Capacité</th><th></th></tr></thead>
  <tbody>{rows}</tbody>
</table></div>"#
        )
    };

    let booking_form = if rooms.is_empty() {
        String::from(r#"<p class="empty">Créez d'abord une salle.</p>"#)
    } else {
        let options: String = rooms
            .iter()
            .map(|record| {
                format!(
                    r#"<option value="{}">{} ({} pers.)</option>"#,
                    record.id,
                    escape(&record.room.get_name()),
                    record.room.get_max_capacity().get()
                )
            })
            .collect();
        format!(
            r#"<form class="form" method="post" action="/ui/reservations">
  <label>Salle<select name="room_id">{options}</select></label>
  <div class="row">
    <label>Début<input type="datetime-local" name="start_at"></label>
    <label>Fin<input type="datetime-local" name="end_at"></label>
  </div>
  <label>Nombre de personnes<input type="number" name="nb_people" placeholder="4"></label>
  <button type="submit">Réserver</button>
</form>"#
        )
    };

    let room_names: HashMap<i64, String> = rooms
        .iter()
        .map(|record| (record.id, record.room.get_name()))
        .collect();

    let content = format!(
        r#"<div class="grid">
  <section class="card">
    <h2>Salles</h2>
    {rooms_table}
    <h3>Ajouter une salle</h3>
    {add_room_form}
  </section>
  <section class="card">
    <h2>Réserver une salle</h2>
    {booking_form}
  </section>
  <section class="card card-wide">
    <div class="card-header">
      <h2>Réservations du {day_label}</h2>
      <form class="inline-form" method="get" action="/">
        <input type="date" name="date" value="{day_value}">
        <button class="button-small" type="submit">Afficher</button>
      </form>
    </div>
    {day_table}
  </section>
</div>"#,
        add_room_form = room_form("/ui/salles", "", "", "Ajouter"),
        day_label = day.format("%d/%m/%Y"),
        day_value = day.format("%Y-%m-%d"),
        day_table = bookings_table(day_bookings, Some(&room_names)),
    );

    layout("Accueil", flash, &content)
}

/// Page of one room: edit form and its bookings
pub fn room_page(record: &RoomRecord, bookings: &[BookingRecord], flash: &Flash) -> String {
    let name = record.room.get_name();
    let content = format!(
        r#"<p><a href="/">← Toutes les salles</a></p>
<h1>{title}</h1>
<div class="grid">
  <section class="card">
    <h2>Modifier la salle</h2>
    {edit_form}
    <form class="danger-zone" method="post" action="/ui/salles/{id}/supprimer">
      <button class="button-danger" type="submit">Supprimer la salle et ses réservations</button>
    </form>
  </section>
  <section class="card">
    <h2>Réservations de la salle</h2>
    {table}
  </section>
</div>"#,
        title = escape(&name),
        edit_form = room_form(
            &format!("/ui/salles/{}/modifier", record.id),
            &name,
            &record.room.get_max_capacity().get().to_string(),
            "Enregistrer"
        ),
        id = record.id,
        table = bookings_table(bookings, None),
    );

    layout(&name, flash, &content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_html_test() {
        assert_eq!(
            escape(r#"<a href="x">'&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn format_datetime_test() {
        let value = NaiveDateTime::parse_from_str("2026-12-01 09:05", "%Y-%m-%d %H:%M").unwrap();

        assert_eq!(format_datetime(value), "01/12/2026 09:05");
    }

    #[test]
    fn layout_shows_error_flash_test() {
        let html = layout("Test", &Flash::Error(String::from("Oups <b>")), "");

        assert!(html.contains(r#"<p class="flash flash-error">Oups &lt;b&gt;</p>"#));
    }

    #[test]
    fn empty_bookings_table_test() {
        assert!(bookings_table(&[], None).contains("Aucune réservation."));
    }
}
