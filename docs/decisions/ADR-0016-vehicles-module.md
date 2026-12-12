# ADR-0016: Vehicles module

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27); vehicle cost categories in ADR-0026 (2026-12-06)

## Context

The owner wants to monitor spending on each vehicle (fuel, insurance, service and so on). This is for monitoring running costs, not for treating vehicles as an investment. The client has two cars. ADR-0008 already allows assets with role `vehicle`. This decision defines what the vehicle-specific features are.

## Decision

- **Module toggle.** "Vehicles" is a module in Settings, off by default (ADR-0014). Vehicles are assets with role `vehicle`.
- **Vehicle page:**
  - **Costs by category**, per month and per year: fuel, insurance, service, tyres, leasing, parking, tolls, other.
  - **Cost per km**, when odometer readings exist.
  - **Fuel log.** A fuel expense line has optional fields:
    - litres;
    - odometer;
    - full tank (yes/no).
  
    From these the page shows average consumption (l/100 km, computed between full-tank fills) and the trend of price per litre.
  - **Reminders by date and/or mileage:**
    - insurance renewal (OC/AC);
    - technical inspection;
    - oil service;
    - tyre change.
    
    Upcoming and overdue reminders are also shown on the Dashboard.
  - **Leasing contract**, if there is one (ADR-0015).
- **Smart default.** Fuel defaults to the only vehicle when exactly one exists.
- **Comparison.** Vehicles side by side: cost per month, cost per km, consumption.

## Consequences

- The fuel fields are optional and appear only on lines with category "Fuel" and a vehicle selected. Users who do not care just enter the amount.
- Consumption needs at least two full-tank fills with odometer readings. The page shows an explanation until then.
- Reminders need a small table and a dashboard widget.

## Alternatives

- A separate fuel log table: duplicates amount, date and account already stored on the transaction. Rejected in favour of nullable fields on transaction lines.
- Vehicles as plain categories ("Fuel - car 1"): this is exactly the category explosion that failed before (ADR-0008). Rejected.
