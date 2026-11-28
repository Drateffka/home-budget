# ADR-0001: Technology stack: Tauri 2 + Svelte + SQLite

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

We need a lightweight desktop app with a simple installer, a pleasant minimalist UI, charts and a local database. The owner usually works in Python but is open to other technologies.

## Decision

Tauri 2 + Svelte (TypeScript) + SQLite. Business logic (balances, currency conversion, aggregates) is computed in SQL and in Rust or TS. The UI holds no state that is not in the database.

## Consequences

- Small `.msi`/`.exe` installer and data in one `.db` file, so a backup is just a copy of that file.
- Building requires Node.js, Rust and MS C++ Build Tools (see README).
- Changing the code yourself requires basic TS and Svelte. The Rust layer should be as thin as possible.

## Alternatives

| Option | Pros | Cons |
|---|---|---|
| **Tauri 2 + Svelte/TS + SQLite** | installer about 5-10 MB, modern UI, good chart libraries, dark mode | three languages in the stack (Rust, TS, SQL), steeper learning curve |
| PySide6 (Qt) + SQLite | familiar language (Python), mature library | 60-100 MB installer, polishing the look is laborious |
| Flet (Flutter in Python) | quick, good-looking UI in Python | younger technology, weaker charts and packaging |
