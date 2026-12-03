mod database;
mod entities;
mod front;
mod handlers;
mod router;
mod services;

use database::Database;

/// Fichier SQLite de l'application (le dossier est créé s'il n'existe pas)
const DATABASE_PATH: &str = "data/planning.db";

#[tokio::main]
async fn main() {
    let database = Database::connect(DATABASE_PATH)
        .await
        .expect("impossible d'ouvrir la base de données");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("impossible d'ouvrir le port 3000");

    println!("Serveur démarré sur http://127.0.0.1:3000 (Ctrl+C pour arrêter)");

    axum::serve(listener, router::app(database.clone()))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("erreur du serveur");

    database.close().await;
    println!("Serveur arrêté proprement.");
}

/// Waits for Ctrl+C, then lets axum finish the requests in progress
async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("impossible d'écouter Ctrl+C");
    println!("\nArrêt demandé, fin des requêtes en cours...");
}
