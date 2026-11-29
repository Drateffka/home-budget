# ADR-0008: Tracked assets as a second dimension

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

The client owns 5 properties and 2 cars. She wants to know how much she pays for gas, electricity, rent, internet, insurance and fuel at each place and for each vehicle, and how much each property earns.

Earlier attempts used categories such as "Gas - flat X" or two-level categories. That multiplies categories (place x type of cost), makes cross-place reports ("all electricity") hard, and breaks when a property is bought or sold. The root cause: the location was encoded in the category.

## Decision

- **Two independent dimensions on each transaction line:**
  - category = what (Gas, Electricity, Rent, Internet, Insurance, Fuel, Repairs);
  - asset = for which property, vehicle or other object (optional).
- **Categories stay flat and generic.** Location is never encoded in category names.
- Table `assets`:
  - kind: `real_estate`, `vehicle`, `precious_metal`, `securities`, `other`;
  - name, purchase date, purchase price, notes, archived.
- Table `asset_valuations`: date, value, currency. It is the value history used by the equity panel (ADR-0010).
- **Bills control:** table `bill_schedules` per asset + category, with expected frequency, expected amount and due day. For each period the status is:
  - `paid`;
  - `missing`: no matching line by the due day plus a grace period;
  - `unusual`: amount deviates by more than 20% from the 12-month average.
- Reports:
  - asset x category x month matrix;
  - P&L per asset: income (e.g. rent) - operating costs, with capital outlays shown separately (ADR-0006);
  - yield = annual net income / current value.

## Consequences

- The client keeps a short category list, and per-place analysis comes from the asset dimension.
- Quick add and CSV import rules can set the asset too ("description contains PGNiG and the account is ..." -> Gas, Flat X).
- New views: Assets panel, asset detail, bills control (see features spec).

## Alternatives

- Two-level categories (place > cost type): the current failing approach. Rejected.
- Tags for places: no typed data (value, kind, purchase price) and easy to mistype. Rejected.

## Amendments (2026-11-27)

- **Asset tracking is optional.** A Settings toggle, off by default. With it off, no asset field appears anywhere. The asset field appears in quick add only after the first asset is created ([ADR-0014](ADR-0014-simple-by-default.md)).
- **Assets have a role** (`assets.role`):
  - `own_use`: a home you live in. Its bills are ordinary operating costs, shown as monthly cost of living per place, for comparison only; no yield. Capital outlays are shown apart from the cost of living and, since TST-040 (owner, 2026-11-29), can be marked as increasing the value of the home, as for a rental.
  - `rental`: income, operating costs, capital outlays and yield.
  - `vehicle`: running costs per car.
  - Other kinds (precious metals, securities, other) default to `own_use` and are used mainly for net worth.
- Bill schedules are optional and created from the asset page ("expect this bill every N months").
