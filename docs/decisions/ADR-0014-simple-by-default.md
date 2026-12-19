# ADR-0014: Simple by default, powerful on demand

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

ADR-0006 to ADR-0011 add assets, splits, expense classes, goals and bill schedules. The client needs them. The owner, with one home and no rentals, does not, and must not pay for them with a more complicated app. The owner asked explicitly for user-friendliness.

## Decision

Advanced features stay invisible until the user turns them on or creates the first item. Concrete rules:

- **Asset tracking is a Settings toggle, off by default.** With it off, adding a transaction means: amount, category, account, date, description. Nothing more. The asset field appears only after the first asset is created.
- **Assets have a role:**
  - `own_use`: a home you live in. Its bills are ordinary operating costs, shown as monthly cost of living per place for comparison. No yield.
  - `rental`: income, operating costs, capital outlays, yield.
  - `vehicle`: running costs per car.
  - Own-use home bills are never capital outlays.
- **The expense class (operating or capital) is set once on the category**, e.g. a category "Rental equipment" marked capital. It is never chosen per transaction. The default is operating.
- **Splitting is hidden behind a "Split" link.** Most transactions have one line.
- **Smart defaults:**
  - suggest the asset and category last used for the same description;
  - if only one vehicle exists, fuel defaults to it.
- **Goals are optional.** With no goals, the dashboard still shows the savings rate automatically. The budget has no mandatory savings or investment rows.
- **Bill schedules are optional**, created from an asset page ("expect this bill every N months").
- Overall the app has fewer concepts than the Excel: one transfer type instead of four.

## Modules (amended 2026-11-27)

Advanced features are grouped into **modules** in Settings. Every module is off by default. The core (accounts, transactions, categories, budget, dashboard, import, recurring transactions) is always on.

| Module | What it turns on |
|---|---|
| Properties | asset tracking for real estate (`own_use`, `rental`), bill schedules, Assets panel ([ADR-0008](ADR-0008-tracked-assets.md)) |
| Vehicles | vehicle assets, fuel log, reminders, vehicle comparison ([ADR-0016](ADR-0016-vehicles-module.md)) |
| Loans and leasing | `loan` accounts in both directions, leasing contracts ([ADR-0015](ADR-0015-loans-and-leasing.md)) |
| Goals | goals, allocations, planned goal contributions in the budget ([ADR-0009](ADR-0009-savings-as-outcome-and-goals.md)) |

The asset field on transactions appears when Properties or Vehicles is on and at least one matching asset exists.

## Consequences

- Every new feature needs an empty state and a "hidden until used" behaviour.
- Settings get a "Modules" section with one toggle per module.
- Mockups for the advanced views are drawn with the feature turned on, plus the default view with it off.

## Alternatives

- Two app editions (simple / advanced): two code paths, confusing for the family. Rejected.
- Everything always visible: fastest to build, but it overwhelms users who do not need it. Rejected.

## Amendments (2026-12-12)

- Modules after the phase 7 scope review (owner decision):
  - **Budget** becomes a module, off by default. Profiles that already have a budget plan keep it on (migration 0017).
  - **Investments** is a new module ([ADR-0027](ADR-0027-investments-asset-account-pair.md)).
  - **Loans and leasing** is removed: loans are always available as a section of "Konta i kursy", and leasing is deferred.
  - Goals stays a module, planned for the next phase.
- Menu with eight items: Podsumowanie, Transakcje, Budżet, Konta i kursy, Nieruchomości (with the Bills tab), Pojazdy, Inwestycje, Ustawienia. The Import page is removed: the bank import starts from Transakcje, and the old Excel import is in Settings.
