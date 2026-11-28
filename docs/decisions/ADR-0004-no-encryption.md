# ADR-0004: No password and no database encryption

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

An optional password and database encryption (e.g. SQLCipher) were proposed. The owner considered them unnecessary.

## Decision

The app has no login screen and no encryption. The database is a plain SQLite file in the user's data directory.

## Consequences

- Simpler implementation and easy backups, because the file can be opened with any SQLite tool.
- Data protection relies on the operating-system account and disk encryption (e.g. BitLocker). Worth mentioning in the user README.
- Adding encryption later requires a new ADR.

## Alternatives

- SQLCipher with a startup password: protects a copied file, but adds a dependency and a lost-password risk. Rejected.
