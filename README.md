# TP1 Test Driven Development

API et interface web de réservation de salles de réunion, en Rust (axum + SQLite), développées en TDD.

## Dépendances

Ce projet nécessite le langage Rust.\
Vous pouvez installer le langage en suivant ce lien : https://rust-lang.org/tools/install/

Vous devez aussi installer l'outil suivant pour exécuter les tests de mutation:
```bash
cargo install --locked cargo-mutants
```

## Installation et lancement du projet

Vous pouvez lancer un build via la commande suivante (optionnel) :
```bash
cargo build
```

Vous pouvez lancer le projet via la commande suivante :
```bash
cargo run
```

Vous pouvez ensuite accéder à l'application ici : 127.0.0.1:3000

## Tests automatisés
### Tests unitaires

Vous pouvez lancer les tests unitaires du projet via la commande suivante :
```bash
cargo test
```

### Tests de mutation
Vous pouvez afficher la liste des mutations via la commande suivante :
```bash
cargo mutants --list
```

Pour lancer les tests de mutations utilisez la commande suivante :
```bash
cargo mutants
```

## Documentation

Vous pouvez générer et ouvrir la documentation du projet via la commande suivante :
```bash
cargo doc --open
```

## Auteurs

- Elouan TISSIER
- Tom HUBERT

## Utilisation de l'IA

- Pages HTML + CSS créées par Claude Code
- Retours sur la qualité du code, générés par Claude Code
