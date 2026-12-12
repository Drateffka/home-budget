# ADR-0026: Vehicle cost categories

- **Date:** 2026-12-06
- **Status:** Accepted (owner answer Q1, 2026-12-06, through the tester)
- **Backlog:** BBB-117 (related: BBB-043, BBB-044, BBB-086, ADR-0016, ADR-0022)

## Context

Phase 6 first kept vehicle lines on the general categories, with a `fuel` flag on one of them (migration 0014). The owner asked for vehicle expense categories that work the same way as the property ones (ADR-0022), with defaults for fuel, insurance, service, tyres, parking and motorways.

`categories.scope` has a CHECK that allows only `general`, `property` and `property_group`. SQLite cannot change a CHECK in place.

## Decision

1. Migration 0015 rebuilds `categories` with `scope IN ('general', 'property', 'property_group', 'vehicle', 'vehicle_group')`. The ids, the other columns and the fuel index stay. The rebuild runs with `foreign_keys` off, like 0011-0013.
2. `vehicle` categories are expense categories with their own class. `vehicle_group` is one row per profile, the budget and dashboard line "Pojazdy" / "Vehicles", renamable only. The rules of ADR-0022 apply with "vehicle" for "property": the list a line shows, clearing the category when the asset changes, Rust checks (`vehicle_category_required`, `vehicle_required`), one budget row, one dashboard item unless filtered, merge only within a scope.
3. Defaults, seeded in every profile in its language and hidden while the module is off: Paliwo / Fuel, Ubezpieczenie / Insurance, Serwis / Service, Opony / Tyres, Parkingi / Parking, Autostrady / Motorways, all operating.
4. The `fuel` flag stays, with its unique index: at most one fuel category per profile, and it must be an active `vehicle` expense category. The seeded "Paliwo" / "Fuel" gets it. Consumption and price per litre need one known fuel category, and the flag keeps working after a rename. The flagged category cannot be archived or deleted until the flag is moved (`fuel_category_locked`).
5. Turning the module on no longer creates or marks a category (it did in BBB-043).
6. Dev-build data in 0015: vehicle expense lines, recurring template lines and import rules move to the vehicle category with the same name, else to a new one; a fuel flag on a general category is cleared. All or nothing, with the usual pre-migration backup.

## Alternatives

- Keep the general list and only add the six categories there: rejected by the owner's answer, and it mixes car costs into the general budget rows.
- A separate table for vehicle categories: rejected for the same reasons as in ADR-0022.
- Mark fuel by name instead of a flag: rejected, a rename would break consumption.
- Edit 0014 instead of a new migration: rejected, applied migrations are never edited.

## Consequences

- One more rebuild migration and one more scope check in every category picker and in Rust validation.
- The budget and dashboard get a "Vehicles" line next to "Properties".
- Supersedes the sentence "Vehicle lines use the general list" in ADR-0022, section 2, and default 1 of the phase 6 analysis.
