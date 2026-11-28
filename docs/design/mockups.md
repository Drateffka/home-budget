# Mockups and visual direction

- **Last change:** 2026-11-27
- **Status:** Accepted. Direction A "Sage" chosen.

**Mockup canvas:** https://claude.ai/artifact/UaKL8rstTm4d8UpceBcdwm

The canvas is private: only the owner can open it unless she shares it from the Share menu. Every screen has a direction switch (A/B/C) and a dark-mode toggle under Tweaks. Data on the mockups is illustrative.

## Chosen direction: A "Sage" (Szałwia)

| | Value |
|---|---|
| Character | calm, natural |
| Font | Manrope |
| Accent | sage green `#2F6B4F` (dark mode `#86C4A1`) |
| Background | warm `#F4F3EE` (dark mode `#151816`) |
| Surface | `#FFFFFF` (dark mode `#1E2320`) |
| Income | `#2F6B4F` |
| Expenses | terracotta `#B4572B` (dark mode `#E89A6E`) |
| Corner radius | medium (10-14 px) |
| Icons | 1.75 px stroke |

Income and expenses differ in both hue and lightness (readable for colour-vision deficiencies). Both light and dark modes are in scope; the mode follows the system by default.

Directions B "Graphite" and C "Apricot" remain on the canvas for reference only.

## Logo

Odi, the owner's Jack Russell terrier, in black sunglasses (ADR-0017):

- **Drawing:** head in left-facing profile, as a flat vector inside a sage circle.
- **Colours:** accent `#2F6B4F`, tan `#C8874A` and `#9A5F2E`, white, ink `#1F2420`.
- **Files:**
  - `assets/logo/odi-mark.svg`: the source;
  - `assets/logo/odi-mark-1024.png`: input for `tauri icon`;
  - `src-tauri/icons/`: the generated app icons;
  - `src/lib/components/Logo.svelte`: inline copy used in the UI.
- Readable down to 32 px.

## Screens

- Dashboard (analytics)
- Month: transactions
- Budget: planning
- Accounts and rates
- CSV import
- Settings
- Quick-add dialog
- Shared components: sidebar, KPI bar
- Diagrams: app architecture, navigation map

## Done on 2026-11-27

- "Import old Excel" button: disabled, tooltip "Do dorobienia" ("Coming soon").
- Settings: income and expense category tabs; rename action on each category.

## TODO: mockups to draw

All in direction A "Sage", following ADR-0014 (show the default view with advanced features off where relevant):

- [ ] Assets (net worth) view, with its empty state.
- [ ] Asset detail: variants for `own_use`, `rental` and `vehicle`.
- [ ] Bills control.
- [ ] Goals, with its empty state.
- [ ] Settings: language switch (Polski / English) and the "Modules" section (Properties, Vehicles, Loans and leasing, Goals).
- [ ] Loans view: lent and borrowed lists, with its empty state (ADR-0015).
- [ ] Vehicle page: costs, fuel log and consumption, reminders, leasing contract, vehicle comparison (ADR-0016).
