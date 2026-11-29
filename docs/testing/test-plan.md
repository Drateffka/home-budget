# Test plan: Bad Boy Budget v0.0.2

- **Last change:** 2026-11-29
- **Scope:** phase 2 "Everyday use" (BBB-016 to BBB-022, status In test) plus a regression pass over phase 1 (BBB-006 to BBB-015).
- **Sources:** `docs/spec/features.md`, `docs/spec/data-model.md`, ADR-0003, ADR-0006, ADR-0007, ADR-0012, ADR-0014, ADR-0018, `docs/version-history.txt`, and a read-through of the code (white-box).
- **Baseline (2026-11-28):** `cargo test` 8 passed, `npm run check` 0 errors, 0 warnings.

## 1. Approach

| Level | Tool | What it covers | Who runs it |
|---|---|---|---|
| Unit | `cargo test` (`commands.rs`, `recurring.rs`, `dates.rs`) | SQL views, balances, FX, date math, due dates | developer, on every change |
| Type check | `npm run check` | front end types | developer, on every change |
| E2E | Playwright connected to the real app (WebView2 over CDP) | user flows through the UI against the real Rust backend and SQLite | tester, before each version |
| Manual | checklist below (method `M`) | installers, OS integration, visuals, Excel, network, macOS | owner / helper |
| Exploratory | timeboxed sessions (section 6) | what the scripts miss | tester + owner |

Principles:

- Risk first: money calculations and data loss (P1) before visuals (P3).
- Every test runs on a fresh, isolated data folder. Never against the owner's real `budget.db`.
- A found bug gets a `TST-NNN` key in `docs/backlog.md` (template there).

## 2. Environments

| Env | Purpose | Notes |
|---|---|---|
| Windows 11, dev build (`tauri build --debug --no-bundle`) | E2E and most manual tests | PL and EN locale, light and dark theme |
| Windows 11, installer (`.msi` / `.exe`) | install, upgrade, uninstall | clean user profile if possible |
| macOS (family MacBook), `.dmg` from CI | smoke test, Cmd shortcuts, Gatekeeper | only after BBB-023 (first push) |

Test data sets:

- **Empty**: no data folder, first start.
- **Basic**: PLN current account (opening 1 000,00), PLN savings, EUR account, cash; EUR rate 4,30; a few transactions in the current and previous month.
- **Year**: 12 months of income and expenses in several categories, budgets for 3 months (for dashboard, averages, copy budget).

## 3. Entry and exit criteria

- **Entry:** build compiles, `cargo test` and `npm run check` green, version bumped in all three files.
- **Exit for v0.0.2:** all P1 cases passed; no open P1 bug; P2 bugs fixed or moved to BBB-030 with the owner's consent; version history entry matches what was tested.

## 4. Priorities and methods

- **P1**: money, balances, data loss, start of the app. **P2**: main flows and validation. **P3**: cosmetics, texts, edge cases.
- **Method:** `E2E` = Playwright, `M` = manual, `U` = unit test exists or should be added.

## 5. Test cases

### 5.1 First start, language, theme, shell (BBB-008, BBB-009, BBB-022)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| GEN-01 | P1 | E2E | First start with no data | Welcome screen with logo, PL/EN choice, "Start" |
| GEN-02 | P1 | E2E | Choose EN on welcome, start | UI in English; default categories in English (Housing ... Other income); the onboarding wizard opens (BBB-024) and after it the app is usable without visiting Accounts |
| GEN-03 | P2 | E2E | Choose PL, start | Polish UI and Polish categories (Mieszkanie ... Inne przychody) |
| GEN-04 | P2 | E2E | Change language in Settings | Whole UI switches at once, number and date format follow (1 234,56 zł vs PLN 1,234.56); user data (category names) not translated |
| GEN-05 | P2 | E2E | Restart after language change | Language kept |
| GEN-06 | P2 | E2E + M | Theme light / dark / system | Applied at once and kept after restart; "system" follows the OS setting (M: change Windows theme while the app runs) |
| GEN-07 | P2 | E2E | Version under the logo | Shows 0.0.2, equal to `package.json`, `tauri.conf.json`, `Cargo.toml` |
| GEN-08 | P2 | E2E | Sidebar items with all modules off | Dashboard, Month, Budget, Accounts, Import, Settings, Add; no module views |
| GEN-09 | P3 | M | Window resize to the minimum 960x640 | No overlapping or cut-off controls |
| GEN-10 | P3 | M | Work offline (network off) | App starts, font (Manrope) renders, no errors |
| GEN-11 | P2 | E2E | Every string in both languages | No visible raw keys like `tx.repeat` on any screen in PL and EN |
| GEN-12 | P2 | E2E | Success toasts: "Back up now", "Export to CSV", theme change (BBB-071) | Toast with `role="status"` and the message (backup path, file path, "Settings saved"); still visible after 1,5 s, gone by itself within 6 s |
| GEN-13 | P2 | E2E | Error toast: restore a backup whose file was deleted meanwhile (BBB-071) | Toast with `role="alert"` and "Not found."; still visible after 7 s; gone after its "Close" button |
| GEN-14 | P2 | E2E | Real window after start, no viewport emulation (TST-010) | `screenY + outerHeight` <= `availTop + availHeight` (+1 px rounding), `screenX` >= `availLeft` and `screenX + outerWidth` <= `availLeft + availWidth` (1 px tolerance); KPI bar and the sidebar's Settings link fully inside the viewport; quick-add Save inside the viewport and not covered without scrolling |
| GEN-15 | P2 | E2E | Quick add open, 3 error toasts raised meanwhile (restore of a deleted backup, triggered behind the dialog) (BBB-071) | Toasts docked above the dialog; Close, "Add another" (was "Save and add another" before TST-018) and Save inside the viewport, not covered (`elementFromPoint`) and not overlapped by a toast; both saves and Close work while the toasts stay |
| GEN-16 | P2 | E2E | As GEN-15 at 960x640 (viewport emulation) (BBB-071) | Same as GEN-15 |
| GEN-17 | P1 | E2E | Isolation guard: every E2E run (worker fixture in `e2e/fixtures.ts`) snapshots `%APPDATA%\com.badboybudget.app` and `Documents\Bad Boy Budget` (existence, file list, sizes, mtimes; read only) before and after | Both snapshots equal; any difference fails the run and lists the changed paths |

### 5.2 Accounts and exchange rates (BBB-010, BBB-018)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| ACC-01 | P1 | E2E | Create a PLN current account with opening balance 1 000,00 | Listed under its type; balance 1 000,00 zł; net worth in KPI 1 000 zł |
| ACC-02 | P2 | E2E | Empty account name | Error "name required"; nothing saved |
| ACC-03 | P2 | E2E | Duplicate account name (also different case or spaces) | Translated "name taken" message (TST-007) |
| ACC-03b | P3 | E2E | Rename an account to its own name, then to the same name in another case (TST-007) | Both saves succeed, no error |
| ACC-04 | P1 | E2E | EUR account without any EUR rate | Balance in PLN missing or flagged; KPI shows the missing-rate state; adding a transaction gives "missing rate" |
| ACC-05 | P1 | E2E | Set EUR rate 4,30 for today | Base balance = balance x 4,30; net worth updated |
| ACC-06 | P1 | E2E + U | Change the rate after transactions exist | Historical income/expenses in base currency unchanged (ADR-0003); only balance valuation changes |
| ACC-07 | P2 | E2E | Rate field input | Accepts up to 6 decimals, comma or dot; rejects letters; 0 or empty gives "invalid rate" |
| ACC-08 | P2 | E2E | Edit an account (rename, opening balance) | Changes visible in lists, quick-add selects and transaction rows |
| ACC-09 | P1 | E2E | Archive an account with balance | Hidden by default, visible with "show archived"; not offered in quick add; question: still in net worth? (see Q-03) |
| ACC-10 | P2 | E2E | Restore an archived account | Back in the list and in quick add |
| ACC-11 | P2 | E2E | Loan module on: create a "borrowed" loan of 5 000 | Stored as a liability; net worth decreases by 5 000 |
| ACC-12 | P2 | E2E | "Lent" loan of 2 000 | Net worth includes +2 000 |
| ACC-13 | P2 | E2E | Repayment of a borrowed loan as a transfer from the bank to the loan account | Loan balance moves towards 0; net worth unchanged |
| ACC-14 | P2 | E2E | Loan module off with existing loan accounts | Loan type not offered for new accounts; existing loan accounts still visible and editable; no data lost |
| ACC-15 | P2 | M | "Fetch from NBP" online | Message with the table date; EUR/USD/GBP/CHF and other table A currencies get rates dated with the NBP date |
| ACC-16 | P2 | M | "Fetch from NBP" offline | Translated "NBP unavailable" message; existing rates untouched |
| ACC-17 | P2 | M | Automatic NBP fetch on start enabled | First start of the day fetches once (`nbp_last_fetch`); second start the same day does not |
| ACC-18 | P3 | E2E | Add a currency from the "other currencies" list | Currency appears in the rates table and can get a rate |
| ACC-19 | P2 | E2E | Month change in the KPI bar | Balances show the state at the end of the selected month; month change column correct |
| ACC-20 | P1 | E2E | BBB-026. Delete an unused account "Spare" (50,00) from its card, then "Undo" | Confirm "Delete the account Spare? You can undo it for a few seconds."; toast "Account Spare deleted." with "Undo"; card gone, net worth without it; Undo: "Restored.", card back with its balance, net worth back |
| ACC-21 | P2 | E2E | BBB-026. Delete "Spare", create a new account "Spare" before the toast closes, then "Undo" | Error toast "This can no longer be undone." (still there after 5 s); no "Restored."; exactly one "Spare" |
| ACC-22 | P2 | E2E | BBB-028. New account without transactions | Card shows "Delete", no "Archive"; Cancel on the confirm keeps it; OK deletes it ("Account Spare deleted."), no "Show archived", net worth and quick-add accounts without it |
| ACC-23 | P1 | E2E | BBB-028. Archive PKO (balance 900,00 after an expense) | "Archive" shown, no "Delete"; confirm "PKO has a balance of ...900.00. Archive anyway? Archived accounts still count in history but are hidden from lists."; Cancel: not archived, no toast; OK: "Account PKO archived.", hidden, "Show archived (1)"; Restore: "Account PKO restored." |
| ACC-24 | P2 | E2E | BBB-028. Account with a transaction and balance 0,00, Archive, then Restore | No confirmation; "Account Wallet archived."; hidden; Restore gives "Account Wallet restored." and it is back in quick add |
| ACC-25 | P2 | E2E | TST-014. Delete unused account "PKO", create "pko", Undo on the first toast | "This can no longer be undone.", no "Restored."; exactly one account named pko in any case ("pko"); net worth unchanged |

### 5.3 Categories (BBB-011)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| CAT-01 | P2 | E2E | Add expense and income categories | Appear in the right tab and in quick add for the matching kind only |
| CAT-02 | P2 | E2E | Rename a used category | New name everywhere, including past transactions |
| CAT-03 | P1 | E2E | Change class operating -> capital on a used category | Month result and KPI move the amount from operating to capital; savings rate recomputed |
| CAT-04 | P2 | E2E | Archive a used category | Not offered in quick add; past transactions keep it; restore brings it back |
| CAT-05 | P2 | E2E | Delete an unused category | Removed |
| CAT-06 | P2 | E2E | Category with a budget plan or a recurring rule but no transactions | No Delete button, only Archive/Merge; usage label shows "· plan" / "· recurring" (TST-006) |
| CAT-07 | P1 | E2E | Merge A into B (confirm) | All transactions of A now in B; A archived; A's budget plans removed; totals preserved |
| CAT-08 | P2 | E2E | Merge, cancel the confirm dialog | Nothing changes |
| CAT-09 | P1 | E2E | Delete a category used only by a recurring rule template | Recurring list and pending items still work (see D-02) |
| CAT-10 | P3 | E2E | Very long name (100+ chars), Polish diacritics, emoji, `"`/`;` | Saved and displayed without breaking layout; CSV export quotes it correctly |
| CAT-11 | P2 | E2E | BBB-026. Settings: trash "Delete: Gifts" on an unused category, then "Undo" | Toast "Category Gifts deleted." with "Undo"; row gone; Undo: "Restored.", row and its Delete button back, Gifts offered in quick add again |

### 5.4 Quick add and transactions (BBB-012, TST-002)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| TX-01 | P1 | E2E | Expense 12,50 zł in Food, today | Row in Month under today; balance -12,50; KPI expenses +12,50 |
| TX-02 | P1 | E2E | Income 5 000 in Salary | KPI income, result, savings rate updated without reload |
| TX-03 | P1 | E2E | PLN -> PLN transfer | Both balances change; income/expense KPIs unchanged; net worth unchanged |
| TX-04 | P1 | E2E | PLN -> EUR transfer 430 zł / 100 EUR | Second amount required; implied rate 4,3000 shown; EUR balance +100 |
| TX-05 | P2 | E2E | Transfer without target account / same account | "target account required"; same account not selectable |
| TX-06 | P2 | E2E | Amount 0, empty, letters, `1,2,3`, `12.345` | Mask: digits and one separator, max 2 decimals; save gives "amount must be positive" for 0 / empty |
| TX-07 | P2 | E2E | Expense without category | "category required" |
| TX-08 | P1 | E2E | Keyboard only: N, type amount, Tab to fields, Enter | Saved and closed; Ctrl+Enter saves and keeps the dialog open, cleared, focus on amount |
| TX-09 | P2 | E2E | N while typing in an input (e.g. Month search) | Dialog does not open, letter typed |
| TX-10 | P2 | E2E | Esc and click outside | Dialog closes, nothing saved |
| TX-11 | P2 | E2E | "Add another" button (named "Save and add another" before TST-018) | Same as Ctrl+Enter |
| TX-12 | P2 | E2E | Description suggestions: type 2+ letters of an earlier description, pick it | Kind, category and account filled; amount filled only if empty |
| TX-13 | P2 | E2E | Last used account remembered | Next quick add preselects it; an archived last account falls back to the first usable one |
| TX-14 | P2 | E2E | Default date when another month is selected | 1st day of the selected month; current month gives today |
| TX-15 | P1 | E2E | Edit a transaction: amount, category, account, date to another month | Moves to the other month; both months' totals and balances correct |
| TX-16 | P1 | E2E | Delete a transaction (confirm) | Removed; balances and KPI restored; cancel keeps it |
| TX-17 | P2 | E2E | Switch kind after choosing a category | Category reset; categories of the new kind shown |
| TX-18 | P2 | E2E | Expense in EUR account | Month row shows EUR amount and "≈ PLN"; KPI uses the rate of the day |
| TX-19 | P2 | E2E | Expense dated before the account opening date | Decide expected behaviour (see Q-04) |
| TX-20 | P3 | E2E | Large amount 9 999 999,99 | Saved and shown exactly, no rounding |
| TX-21 | P2 | E2E | No accounts at all, press N | Message "no accounts"; save not possible |
| TX-22 | P2 | E2E | Double-click Save | Exactly one transaction created |
| TX-23 | P2 | E2E | Quick add at 1360x880 (viewport emulation), expense and transfer PLN -> EUR with Repeat (TST-009) | Whole dialog inside the viewport; title and Save visible and not covered; nothing scrolls |
| TX-24 | P3 | E2E | Quick add at 960x640 (viewport emulation): expense, transfer PLN -> EUR, expense with 3 split lines and Repeat (TST-009) | Dialog inside the viewport; title and Save visible and not covered, also after scrolling the middle to the bottom; only the middle part may scroll |
| TX-25 | P1 | E2E | BBB-026. Delete an expense of 100 from quick add (confirm), then "Undo" | Confirm "Delete for sure? You can undo it for a few seconds."; toast "Transaction deleted." with "Undo"; row gone, net worth 1 000; Undo: "Restored.", row back, net worth 900 and expenses 100 again, no error |
| TX-25b | P2 | E2E | BBB-026. Cancel the delete confirmation | Transaction kept, no "Transaction deleted." toast |
| TX-26 | P2 | E2E | BBB-026. Delete a transaction and do not undo | Toast with "Undo" still there after 6 s, gone within 11 s; transaction stays deleted after navigating |
| TX-27 | P2 | E2E | BBB-026. Delete a transaction, "Switch profile", open the same profile | Undo no longer possible (toast gone, or Undo gives "This can no longer be undone."); transaction stays deleted |
| TX-28 | P1 | E2E | TST-013. Category "Cinema" with transaction T; delete T, delete "Cinema" in Settings; Undo on T's toast; Undo on the category toast; Undo on the error toast | Error toast "Restore the deleted category or account first, then try again." with its own Undo, no "Restored."; category restored ("Restored."); retry restores T with category Cinema and the net worth |
| TX-29 | P3 | E2E | TST-018. Quick add footer in EN and PL at 1280x672 and 960x640 (viewport emulation) | No shortcut hint line and no "Esc" text; footer text is only "Add another (Ctrl+Enter)" and "Save (Enter)" (PL "Dodaj kolejną (Ctrl+Enter)", "Zapisz (Enter)"); accessible names "Add another" / "Save" ("Dodaj kolejną" / "Zapisz"), `aria-keyshortcuts` Control+Enter / Enter; each label on one line, not clipped, no taller than the single-line Close button, inside the viewport. Enter / Ctrl+Enter behaviour stays covered by TX-08 |
| TX-30 | P2 | E2E | TST-022. Earlier "Water bill" 90; Quick add, type "Wat", click the suggestion; Ctrl+Enter; pick the suggestion again, Esc | The suggestion button disappears and focus is on the description field (spec: Keyboard); Ctrl+Enter saves and keeps the dialog, cleared, focus on amount; after the second pick Esc closes the dialog, no dialog left; Month has two "Water bill" rows (the second pick not saved) |
| TX-31 | P2 | E2E | TST-022. EUR account without a rate; Save with the mouse (backend `missing_rate`), Esc; N, Enter from the amount field, Esc | Alert "no exchange rate", Save enabled and focused, Esc closes; Enter: alert, amount field still focused, Esc closes; nothing saved ("No transactions this month") |
| TX-32 | P2 | E2E | TST-022. New dialog with typed values and an edit dialog with a changed amount; focus blurred to the page body, Esc | `document.activeElement` is body; Esc closes both dialogs; nothing saved, the edited amount unchanged (40,00, net worth 960) |

### 5.5 Split lines (BBB-017, ADR-0007)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| SPL-01 | P1 | E2E | Total 100, split 60 Food + 40 Household | Saved; Month shows "split (2)"; budget and category totals get 60 and 40 |
| SPL-02 | P1 | E2E | Lines do not sum to total | "Remaining" shown in red; save blocked with "lines must sum to total" |
| SPL-03 | P2 | E2E | Add a third line | New line prefilled with the remaining amount |
| SPL-04 | P2 | E2E | Remove a line | Not possible below 2 lines |
| SPL-05 | P2 | E2E | Line without category | "category required" |
| SPL-06 | P2 | E2E | "Unsplit" | Back to one category (the first line's); total kept |
| SPL-07 | P1 | E2E | Edit a split transaction | Lines loaded correctly; changing one line keeps the sum rule |
| SPL-08 | P2 | E2E | Split + Repeat monthly | Generated occurrences keep all lines |
| SPL-09 | P3 | E2E | Split, then switch kind | Lines cleared |
| SPL-10 | P2 | E2E | Search in Month by the category of the 2nd line | Decide expected behaviour (today only "split (n)" is searchable) |

### 5.6 Recurring transactions (BBB-016)

Recurring tests control "today" in the UI (Playwright clock), because due dates are computed from the date sent by the front end.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| REC-01 | P1 | E2E | Expense today with "Repeat: monthly", not automatic | Rule in Settings with next date = same day next month; no pending item today |
| REC-02 | P1 | E2E | Expense dated 3 months ago, monthly, not automatic | 3 pending items in Month "To confirm", oldest first |
| REC-03 | P1 | E2E | Confirm pending items oldest first | Each becomes a transaction on its own date; list shrinks; balances correct |
| REC-04 | P1 | E2E | Confirm or skip the newest pending item first | Older pending items stay in the list (see D-01) |
| REC-05 | P1 | E2E | Skip | No transaction; item gone; does not come back after restart |
| REC-06 | P1 | E2E | Automatic rule, start date 2 months ago, restart the app | Missed occurrences created once on start; second restart creates nothing more |
| REC-07 | P1 | U + E2E | 31st of the month, monthly | Feb 28/29, Mar 31, Apr 30 (clamped, day kept) |
| REC-08 | P2 | U + E2E | Weekly, every 2 weeks, every 2/3/6 months, yearly from Feb 29 | Correct dates for each option |
| REC-09 | P2 | E2E | Set end date in Settings | No occurrences after it; next date empty after the end |
| REC-10 | P2 | E2E | Toggle automatic in Settings | Pending items of that rule disappear from Month and are created on next start |
| REC-11 | P1 | E2E | Delete a rule | Rule gone; already generated transactions stay (unlinked) |
| REC-12 | P2 | E2E | Edit a generated transaction | Note "part of a recurring series"; Repeat field hidden; rule template unchanged (question Q-05) |
| REC-13 | P2 | E2E | Add "Repeat" while editing an existing non-recurring transaction | Rule created from the edited transaction |
| REC-14 | P2 | E2E | Recurring transfer between currencies | Occurrences carry both amounts |
| REC-15 | P2 | E2E | Rule whose account was archived | Decide expected behaviour (today it keeps generating into the archived account, Q-06) |
| REC-16 | P2 | E2E | Delete a recurring transaction's source transaction | Rule still works (template is a copy) |
| REC-17 | P3 | M | Rule older than 1 000 periods (weekly since 2006) | Not realistic; note only |

### 5.7 Month view (BBB-013)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| MON-01 | P1 | E2E | Transactions grouped by day, newest first | Day header with day total (income - expenses, base currency) |
| MON-02 | P2 | E2E | Kind filters with counts | Counts match; filter shows only that kind |
| MON-03 | P2 | E2E | Search by description, category, account, amount (`12,50` and `12.50`) | Matching rows only; case-insensitive; Polish diacritics work |
| MON-04 | P2 | E2E | Budget side panel | Plan / real / left per planned expense category; over budget marked by text and colour |
| MON-05 | P1 | E2E | Account balances opening -> closing | Opening = closing of the previous month; closing = opening + month movements |
| MON-06 | P2 | E2E | Archived account with movement in the month | Still listed for that month |
| MON-07 | P2 | E2E | Empty month | Empty state with one clear action |
| MON-08 | P2 | E2E | Click a row | Opens edit dialog for that transaction |
| MON-09 | P2 | E2E | BBB-025. Group "Search scope" with "This month" / "All months" | "This month" pressed by default; it searches only the selected month ("żabka" from 2 months ago: "Nothing matches the search.", no month headings); switching back from All months restores that |
| MON-10 | P1 | E2E | BBB-025. All months: description, category ("GIFTS"), account ("łódź savings"), amount "186,40" / "186.40" / "186.4" / "186", account "pko" | Matching transactions from other months only; newest first; grouped under month headings ("November 2026" ...) |
| MON-11 | P2 | E2E | BBB-025. All months with Polish letters in another case: "żabka", "ŻaBkA" for "ŻABKA Nowa", "ŁÓDŹ" for account "Łódź Savings" | Found (case-insensitive incl. Polish letters) |
| MON-12 | P2 | E2E | BBB-025. Kind filters on All months results | Counts from the results (All 4, Expenses 3, Income 1, Transfers 0); Income shows only the income row under its month |
| MON-13 | P3 | E2E | BBB-025. All months with an empty query | Hint "Type a description, category, account or amount to search all months."; no rows |
| MON-14 | P2 | E2E | BBB-025. Click an All months result from another month, edit and save | "Edit transaction" with its description, amount and date; after saving, the results show the new description and All months stays selected |
| MON-15 | P2 | E2E | TST-015. All months with results for "birthday"; `search_transactions` made to fail (`no_profile`, `window.fetch` wrapped in the page); type "żabka"; restore `fetch`, type "kiosk" and "żabka" | Error toast "No profile is open. Choose a profile first."; previous results stay (not blank, no "Nothing matches"); later searches show their results |
| MON-15b | P3 | E2E | TST-015. As MON-15 with the first search failing | Error toast; after restoring `fetch` the next search shows results |
| MON-16 | P2 | E2E | TST-015, TST-016. `list_transactions` made to fail; Previous month; restore `fetch`, Previous month twice | Error toast "No profile is open. Choose a profile first."; previously loaded rows stay and the heading returns to the current month; then each Previous goes back one month with that month's rows |
| MON-17 | P2 | E2E | TST-016. `list_transactions` made to fail; Next month, then Previous month; restore `fetch`, Previous, Next, Previous twice | After each failure the Month heading and the KPI bar month label stay on the current month and the current month's rows stay; after restoring `fetch` every Previous/Next moves exactly one month and shows that month's rows |

### 5.8 Budget (BBB-014)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| BUD-01 | P1 | E2E | Plan per category, real, left, % used | Expense left = plan - real; income missing = plan - real; colours by favourable result |
| BUD-02 | P2 | E2E | Clear a plan | Plan removed (not 0) |
| BUD-03 | P1 | E2E | Copy from previous month | Empty previous month: info toast, nothing changes; existing plan: confirmation, Cancel keeps it, OK replaces it exactly (no merge) (TST-008) |
| BUD-03b | P1 | E2E | Copy when both months have plans; empty current month first (TST-008) | Empty current month: copied without a question; with a plan: confirmation; Cancel keeps the values, OK replaces them; "Plan copied" toast |
| BUD-03c | P1 | E2E | Previous month plans only Food, current plans Food and Gifts; copy, OK (TST-008) | Current month equals the previous one (Gifts plan removed, no merge); question says "Replace", not "add" |
| BUD-04 | P2 | E2E | Set from average | Average over the last 6 months with data (as in Excel) |
| BUD-04b | P2 | E2E | "Set from averages" with and without an existing plan (TST-008) | No plan: set without a question; with a plan: confirmation; Cancel keeps the values, OK sets the averages |
| BUD-05 | P2 | E2E | "Left to allocate" | Planned income - planned expenses |
| BUD-06 | P2 | E2E | KPI "left in budget" | Planned expenses - all expenses (operating + capital) |
| BUD-07 | P3 | E2E | Archived category | Not in the budget list |

### 5.9 Dashboard and KPI bar (BBB-009, BBB-015)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| KPI-01 | P1 | E2E | All KPI values against the "Basic" set computed by hand | Net worth, change, income, expenses, result, left in budget, savings rate match |
| KPI-02 | P1 | E2E | Add / edit / delete a transaction | KPI bar updates without navigation |
| KPI-03 | P2 | E2E | Month switcher | Changes Month, Budget, Accounts and KPI together |
| KPI-04 | P2 | E2E | Income 0 | Savings rate shown as "–", no division error |
| KPI-05 | P2 | E2E | Capital expense | Not in result; reduces cash flow and savings rate |
| KPI-06 | P3 | E2E | TST-020. KPI bar at 1280x672 (viewport emulation): short values first, then an account with opening balance 123 456 789 plus income 9 876 543,21 and expense 1 234 567,89 this month | Still one row: month block and every KPI share one vertical centre line (spread <= 4 px), header height within 2 px of the short-value height; nothing clipped or outside the header |
| KPI-07 | P3 | E2E | TST-020. Same long values at 960x640 | No horizontal scroll of the page or the header; month block and every KPI inside the header and the viewport; month label on one line; no value clipped |
| DSH-01 | P2 | E2E | Year summary on the "Year" set | Totals equal the sum of the 12 months |
| DSH-02 | P2 | M | Charts: income vs expenses, net worth trend, expenses by category, heat map | Readable in both themes and both languages; values match the Month view |
| DSH-03 | P3 | M | Year with no data | Empty state, no broken charts |

Known gaps: DSH-01 to DSH-03 are not automated as their own spec. Dashboard behaviour under the property filter is covered by PFLT-07, PFLT-08 and PFLT-10 (`e2e/property-filter.spec.ts`).

### 5.10 Backups and restore (BBB-019)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| BAK-01 | P1 | E2E | First start of the day with data | One automatic backup in `Documents\Bad Boy Budget\backups\<profile-id>` (or the chosen folder, BBB-029); a second start the same day adds none |
| BAK-02 | P2 | E2E | First start with no accounts | No backup created |
| BAK-03 | P1 | E2E | "Back up now" | New file in the list with size; message with the path |
| BAK-04 | P1 | E2E | Restore an older backup | Confirm dialog; current data saved as `...-before-restore.db`; data equals the backup; UI refreshed without restart |
| BAK-05 | P1 | E2E | Restore the "before-restore" file | Returns to the state before the restore |
| BAK-06 | P2 | E2E | Keep 30 | 31st backup removes the oldest |
| BAK-07 | P2 | M | "Open folder" | Explorer opens the right folder |
| BAK-08 | P2 | M | Backup opened in DB Browser for SQLite | Valid database, same row counts |
| BAK-09 | P3 | E2E | Restore when a backup file was deleted meanwhile | Translated "not found" |
| BAK-10 | P1 | E2E | BBB-029. Settings > Backups, group "Backup folder" (`BBB_E2E_DIALOG_PATH` = a new folder): Change folder… with copy on; add a transaction; Back up now; Use default folder with copy off; Change folder… again; restore a copied backup | Default path `<BBB_DATA_DIR>\Bad Boy Budget\backups\<id>` marked "(default)", no "Use default folder", copy checked; change: "Backups will be saved in: <path>. Copied N existing backups.", originals unchanged in the default folder, list shows the new folder; backup written only to the new folder; back to default: toast without "Copied", nothing copied, list from the default folder; restore from the custom folder works (transaction gone, `-before-restore` in the custom folder); backups go to the `<chosen folder>\<profile id>` subfolder (TST-011) |
| BAK-11 | P2 | E2E | BBB-029. Change folder… to a path whose parent is a file | Error toast "Cannot save files in this folder. Choose another one."; path still the default (also after a restart); Back up now still writes to the default folder |
| BAK-12 | P1 | E2E | BBB-029. Custom folder holding `notes.txt`, `photo.db`, `backup-manual.db`, `backup-2020-01-01.db`, `old-backup-...db` and 30 app-named old backups; change to it, Back up now | Exactly 30 app backups kept, the oldest app-named ones removed; other files untouched and never listed; list shows 30 entries; backups go to the `<chosen folder>\<profile id>` subfolder (TST-011) |
| BAK-13 | P1 | E2E | TST-011. Profiles "My budget" and "Jan" both choose the same custom folder `OneDrive\Budget`; 30 old app-named backups seeded in Jan's subfolder; Back up now in each; restore in "My budget" | Files land in `<custom>\<profile id>\` (none directly in `<custom>`); each Settings list shows only its own subfolder; "My budget"'s backup leaves Jan's 30 files untouched, Jan's backup prunes only his subfolder to 30; restoring in "My budget" writes `-before-restore` in its own subfolder, Jan's files and data (account, transactions) unchanged |
| BAK-14 | P1 | E2E | TST-012. Custom folder chosen; close the app, delete today's backups, replace the custom folder with a plain file; reopen the profile (has an account); then recreate the folder and reopen Settings | One new backup in the default `backups\<id>`; persistent warning toast (`.toast.warning`, role alert) "The backup folder <custom>\<id> is not available. Today's backup was saved in the default folder <default>." still shown after 6 s; Settings shows the effective path and `backup-folder-unavailable` with the documented text; after the folder is back the warning line is gone |

### 5.11 CSV export (BBB-020)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| EXP-01 | P1 | E2E | Export the current year in PL | File in `Documents\Bad Boy Budget\export\<profile-id>`; UTF-8 BOM, `;`, decimal comma, Polish header |
| EXP-02 | P2 | E2E | Export all years | Every transaction present |
| EXP-03 | P2 | E2E | Export in EN | `,` separator, decimal dot, English header |
| EXP-04 | P1 | E2E | Split transaction | One row per line; line amounts sum to the total |
| EXP-05 | P2 | E2E | Signs | Expenses negative, income and transfers positive; base amount uses the stored rate |
| EXP-06 | P2 | E2E | Description with `;`, `"`, newline | Field quoted, quotes doubled |
| EXP-07 | P1 | M | Open the PL file in Polish Excel by double-click | Columns split correctly, amounts are numbers, diacritics correct |
| EXP-08 | P3 | M | Data older than 2 years | Only available via "all years" (year list has 3 entries) |

### 5.12 Modules (ADR-0014)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| MOD-01 | P2 | E2E | All modules off by default | No asset field, no module views |
| MOD-02 | P2 | E2E | Turn Loans on and off | Loan account type appears/disappears; data kept |
| MOD-03 | P3 | E2E | Properties, Vehicles, Goals toggles in Settings > Modules (Polish UI; `e2e/properties.spec.ts`) | Properties hint is "Koszty i przychody osobno dla każdego mieszkania i domu." with no in-progress suffix, and turning it on shows the Properties sidebar item and page (phase 4 done); Vehicles and Goals hints still end with " · Moduł w przygotowaniu" / " · Module in progress"; Loans hint has no suffix; no broken views; texts without broken characters (TST-001 regression) |
| MOD-04 | P3 | E2E | TST-019. Settings: where "Exchange rates" lives | "Exchange rates" heading and the NBP auto-fetch toggle are in the Modules card, below the Modules heading; the CSV export card has neither |

### 5.13 Installers and CI (BBB-006, BBB-021)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| INS-01 | P1 | M | Install from `.exe` on Windows | Installs, starts from the Start menu, icon is Odi |
| INS-02 | P1 | M | Upgrade 0.0.1 -> 0.0.2 over existing data | Data kept; migrations applied; daily backup made |
| INS-03 | P2 | M | Uninstall | App removed; data folder and backups kept (confirm expected behaviour) |
| INS-04 | P2 | M | macOS `.dmg` (after BBB-023) | Gatekeeper steps work; Cmd+Enter in quick add |
| INS-05 | P2 | M | CI workflow on a `v*` tag | Both installers attached to the release (after BBB-023) |

### 5.14 Data integrity and calculations (cross-cutting)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| DAT-01 | P1 | E2E | After a mixed scenario, compare UI totals with SQL run on a copy of `budget.db` | Equal to the minor unit |
| DAT-02 | P1 | U | Base amounts rounding: many EUR lines at 4,3271 | Sum of rounded lines vs rounded sum documented; no drift above 1 grosz per line |
| DAT-03 | P1 | M | Kill the app (Task Manager) during save | Database opens on next start, no partial transaction |
| DAT-04 | P2 | M | Two app windows / two instances at once | Decide expected behaviour (single instance or not) |
| DAT-05 | P2 | E2E | Edit an old EUR transaction after its day's rate changed | Decide expected behaviour (see D-03) |

### 5.15 Profiles (BBB-068, ADR-0019)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PRF-01 | P1 | E2E | First start: language PL then EN, name "Anna", avatar plum, "Let's go" | Name prefilled "Mój budżet" / "My budget" by language, sage preselected; profile created and opened in the onboarding wizard (BBB-024); sidebar shows "Anna" and "Switch profile"; `profiles.json` has one profile (`anna-` + 8 chars, `odi-plum`) as `last_profile`; `profiles/<id>/budget.db` exists, no root `budget.db`; English categories |
| PRF-01b | P2 | E2E | First start with a blank profile name | "Enter a name."; no profile opened |
| PRF-02 | P1 | E2E | Restart with one profile | Picker "Who is budgeting today?" with a tile (120 px Odi avatar in its colour, name) and "Add profile"; tile is keyboard focusable; Enter opens the profile on the Dashboard |
| PRF-03 | P1 | E2E | Picker: Add profile with empty name, Esc, then "Kuba", blue, Polski | "Enter a name."; Esc closes without a profile; created and opened in the onboarding wizard in Polish with Polish categories; registry has 2 profiles; after a restart the picker is in Polish ("Kto dziś budżetuje?") with both tiles |
| PRF-04 | P1 | E2E | Two profiles with their own accounts and transactions; Back up now and Export in each; switch from the sidebar | Each profile shows only its own accounts and transactions; backups and exports land only in `Bad Boy Budget/backups/<id>/` and `.../export/<id>/` of the active profile; none in `backups/` itself; switching back sets `last_profile` |
| PRF-05 | P1 | E2E | Restart and open a profile with data, twice the same day | One daily backup in `backups/<id>/` after the first open; none added by the second |
| PRF-06 | P1 | E2E | "Show profile picker on start" off, restart; on again, restart | Off: `show_picker` false, the last profile opens directly with its data, toggle shown off; on: picker shown again |
| PRF-07 | P2 | E2E | Settings > Current profile: rename to "Anna Nowak", avatar Initials | Save disabled until changed; sidebar shows the new name and "AN"; registry name and avatar updated, id and created unchanged; picker tile renamed after restart; data kept |
| PRF-08 | P1 | E2E | Legacy migration: an app-made database copied to `<BBB_DATA_DIR>/budget.db` (with `-wal`/`-shm`), no `profiles.json`, EN locale | One profile "My budget", `odi-sage`, `last_profile`; file moved to `profiles/<id>/budget.db` (root `budget.db` and `-wal` gone); picker in English; account and balance kept |
| PRF-08b | P1 | E2E | As PRF-08 with a PL database | Profile "Mój budżet"; picker in Polish; data kept |
| PRF-09 | P2 | E2E | Profile A dark theme EN, profile B light theme PL; switch both ways | Each profile keeps its own language and theme |
| PRF-10 | P1 | E2E | BBB-069. Picker tile options menu (`BBB_E2E_DIALOG_PATH` set): Esc and a click outside close it; "Export profile" | Menu has "Export profile" and "Delete profile"; toast "Profile exported to <path>"; the file is a SQLite database (header, size a multiple of the page size), no `.part` left |
| PRF-10b | P1 | E2E | BBB-069. Settings > Current profile > "Export profile" while the profile is open | Toast "Profile exported to <path>"; valid SQLite file; profile stays open |
| PRF-11 | P1 | E2E | BBB-069. Profile with account and transaction, avatar plum, exported from Settings; picker > "Import profile"; empty name; then name "Copy of budget" | Dialog prefilled with "My budget" and plum; empty name: "Enter a name."; toast 'Profile "Copy of budget" imported', new tile; registry has the copy (new id, plum), source entry unchanged; the copy has the account and transaction (incl. data written while open); a transaction added in the copy does not appear in the source |
| PRF-12 | P1 | E2E | BBB-069. Import a text file and an empty file | Error "This file is not a Bad Boy Budget profile."; no import dialog; registry and `profiles/` unchanged |
| PRF-12b | P2 | E2E | BBB-069. Import an export whose `user_version` is patched to 9999 | Error "This profile comes from a newer version of the app. Update the app first."; nothing created |
| PRF-13 | P1 | E2E | BBB-069. Delete a non-open profile from the tile menu: type "kuba", "KUBA", "Kub", "Kuba ", " Kuba", Enter, Cancel; then "Kuba" and Delete | "Delete" disabled for every non-exact name, Enter does nothing, Cancel keeps the profile; after Delete: `backups/<id>/backup-<timestamp>-before-delete.db` (valid SQLite), toast 'Profile "Kuba" deleted. Last backup: <that path>', tile gone (also after a restart), `profiles/<id>/` removed, registry without it; other profile intact |
| PRF-14 | P1 | E2E | BBB-069. Delete the open profile from Settings > Current profile | Picker shown (no sidebar); tile gone; before-delete backup and toast with its path; `profiles/<id>/` removed; `last_profile` not the deleted id; other profile opens with its data |
| PRF-15 | P1 | E2E | BBB-069. Export, then delete the only profile from Settings; on the first-start screen "Import profile" with that export | First-start screen (language, "Let's go", "Import profile"); toast with the backup path; registry empty; import adds the profile (new id) and shows the picker with its tile; data restored |
| PRF-16 | P1 | E2E | BBB-069. Legacy migration with `Bad Boy Budget/backups/` holding three `*.db` files, `notes.txt` and a subfolder `older/` with a `.db` | The three `.db` files move (same size) into `backups/<migrated id>/`; `notes.txt` and `older/` stay untouched; after opening, Settings lists the two moved `backup-*` files plus the daily backup |

### 5.16 Onboarding wizard (BBB-024)

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| ONB-01 | P1 | E2E | First start EN, "Let's go"; step 2; Next; Back | "Step 2 of 4", heading "Base currency", radios PLN, EUR, USD, GBP, CHF with PLN checked; only Next (no Back, no Skip, no sidebar); step 3 "Your accounts" with Back and "Skip for now"; Back returns to step 2 with PLN kept |
| ONB-01b | P2 | E2E | First start PL through all steps | "Krok N z 4", "Waluta bazowa", "Dalej", "Twoje konta", "Wstecz", "Pomiń na razie", "Dodaj co najmniej jedno konto.", "Zakończ" opens the Dashboard ("Panel") |
| ONB-02 | P1 | E2E | Step 2: choose EUR, account "Revolut" 50, Finish | Account row currency defaults to EUR; Accounts shows "Base currency: EUR"; the EUR account has no base conversion line |
| ONB-03 | P1 | E2E | Step 3 Next with no account; balance without name; duplicate names (case-insensitive); empty extra row | "Add at least one account.", "Enter a name.", "An account with this name already exists.", each staying on step 3; a completely empty row is ignored and Next goes to step 4 |
| ONB-04 | P2 | E2E | Suggestion chips Personal account, Cash, (Add another account), Savings; remove account 2 | Chips in that order; first chip fills row 1 (Current account), Cash adds row 2 (Cash), Savings fills the empty row 3 (Savings); focus moves to the row's Opening balance; no remove button with one row; after "Remove account 2" rows renumber |
| ONB-05 | P2 | E2E | Type "1a2b,3.456x" into Opening balance | "12,34" |
| ONB-06 | P1 | E2E | Step 4: remove Gifts and Refunds, add "Pets" (Add button) and "Side gig" as Income (Enter); Add with empty name; Finish | Default EN expense and income chips in order; removed chips disappear, new ones appear in their group; "Enter a name."; Settings > Categories: Pets and Side gig present, Gifts and Refunds gone, other defaults kept |
| ONB-07 | P1 | E2E | Accounts PKO 1000 and Wallet (Cash) 200,50 plus an empty row; Enter in a name field; Finish | Enter submits step 3; Finish lands on the Dashboard (`/`, Dashboard current) with net worth PLN 1,201; Accounts lists exactly the two accounts (1,000.00 and 200.50), no New account form |
| ONB-08 | P1 | E2E | Account PKO 300 on step 3, Next, "Skip for now" on step 4 | Lands on Accounts (`/accounts`) with PKO 300.00 saved, no New account form |
| ONB-08b | P1 | E2E | Fill a row on step 3, then "Skip for now" | Nothing saved; Accounts with the New account form open |
| ONB-09 | P1 | E2E | Choose EUR, Next, fill a row, restart, open the profile from the picker | Wizard again at step 2 (no sidebar), EUR still selected; step 3 starts empty with EUR as row currency |
| ONB-10 | P1 | E2E | Finish, restart, open the profile | Dashboard, no wizard |
| ONB-10b | P2 | E2E | Skip on step 3 (no accounts), restart, open the profile | No wizard |
| ONB-11 | P1 | E2E | Profile left at step 2; restart; export it from the tile menu and import it as "Imported"; open both; then Add profile "Second" | Imported profile opens without the wizard; the original still shows it; Add profile dialog shows "Step 1 of 4" and Create profile opens the wizard at step 2 |
| ONB-12 | P2 | E2E | Viewport 960x640: steps 2, 3 (five account rows) and 4 | Card, heading and footer buttons (Back, Skip for now, Next / Finish) inside the viewport; the body scrolls inside the card |

### 5.17 In-app help (BBB-065)

The expected What's new content is read from `docs/version-history-en.txt` / `docs/version-history.txt` (entry whose dash-underlined header contains the `package.json` version), so the tests follow new versions. An upgrade from 0.0.3 is simulated by closing the app and deleting (or downgrading) the `help_seen_version` row in `profiles/<id>/budget.db` with Node's built-in `node:sqlite`, then starting the app again.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| HELP-01 | P1 | E2E | New profile (EN) with an account; restart and open it; click "?" | No dialog opens by itself (also after the restart); no dot, no "New in this version" description; dialog "Help" (modal) with "What's new" selected and focused, "Tour" not selected |
| HELP-02 | P1 | E2E | Open Help in English | Header of the current version, every sub-heading (incl. "New features:"), the same number of top-level and nested bullets as the entry in `version-history-en.txt`, first and last bullet and every nested bullet text; no other version header |
| HELP-02b | P1 | E2E | Switch the language to Polski in Settings, open "Pomoc"; Przewodnik through all steps | As HELP-02 against `version-history.txt` (incl. "Nowe funkcje:"), no English header; tour "1 / 6", "Wstecz" disabled, "Szybkie dodawanie", "Dalej" to "6 / 6", "Zamknij" closes and focus returns to "Pomoc" |
| HELP-03 | P1 | E2E | Tour: Next through all steps, Back twice, Next to the end, Close; reopen, go to step 3, close, reopen | "1 / 6" ... "6 / 6"; each step has one drawing (svg), its own title (quick add, month, budget, dashboard, accounts and rates, settings and backups) and text; Back disabled only on step 1; Next becomes "Close" on step 6 and closes; reopening selects What's new and the tour starts again at "1 / 6" |
| HELP-04 | P1 | E2E | Close with Esc (on What's new and on tour step 2), the close button, a click inside the dialog, a click on the scrim | Each way closes; a click inside does not; focus returns to the "?" button every time |
| HELP-05 | P2 | E2E | Right / Left arrows on the tabs | Tour selected and focused, then What's new; arrows wrap |
| HELP-06 | P1 | E2E | Profile created by the app (setting = current version); remove `help_seen_version`, start, open the profile; go to Month; open Help; Esc; restart; Add profile "Second"; switch back | Dot and description "New in this version" after the upgrade, no dialog by itself, dot stays across views; opening Help (What's new) removes it and writes the current version to the database; no dot after the restart, on the new profile and after switching back |
| HELP-06b | P2 | E2E | As HELP-06 with `help_seen_version` = "0.0.2" | Dot shown; gone after opening Help, also after a restart |
| HELP-07 | P1 | E2E | Help open (tab and tour Next focused): press n / N; then Esc and n | Quick add does not open while help is open, the tour stays on its step; after closing, n opens quick add |
| HELP-08 | P2 | E2E | 960x640, English: sidebar, then Help on What's new (scroll to the last bullet) and every tour step | "?" and Settings inside the sidebar and the viewport, not covered; dialog inside the viewport; title, close button, tabs, Back, Next / Close and the step counter inside the dialog and not covered; the body scrolls to the last bullet with the dialog still fitting |
| HELP-08b | P2 | E2E | As HELP-08 in Polish | Same |
| HELP-09 | P3 | M | Help in dark theme; tour drawings | Drawings use the theme colours and stay readable in dark mode |
| HELP-10 | P3 | M | A build whose version has no entry in the history files | "No release notes for version X." / "Brak opisu zmian dla wersji X." |

### 5.18 Profile photo (BBB-073)

Photos are synthetic PNGs generated in the test (`makePng` in `e2e/photo.spec.ts`: a colour gradient, optionally padded with a `tEXt` chunk to an exact file size); no real photos. Files are given to the hidden file input with `setInputFiles`. The stored photo is checked in `profiles/<id>/budget.db` (table `profile_photo`) and in exported `.bbb` files with `node:sqlite` while the app is closed.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PHOTO-01 | P1 | E2E | Settings > Current profile: "Choose photo…" with a 400x300 PNG; Esc, then Cancel; again: arrow keys, mouse drag, many arrows, zoom slider 2, +, -, slider 4 and +, slider 1 and -; "Use photo"; Save; Switch profile; restart | Hint "PNG, JPEG or WebP, up to 5 MB"; Esc and Cancel close only the crop dialog, no photo choice, Save disabled; "Crop the photo" with a 240 px "Photo position" circle, "Zoom" slider 1 to 4; the image moves with the keys and the drag and always covers the circle; zoom changes the image size, + / - step 0.1 and stop at 4 and 1; after "Use photo" "Own photo" is selected (round 256x256 JPEG), "Change photo…" and "Remove photo" shown, nothing saved yet; after Save registry avatar `photo`, photo in the sidebar and on the picker tile, also after a restart; Settings shows "Own photo" selected |
| PHOTO-02 | P1 | E2E | Welcome screen: English, choose a photo, name "Anna", Let's go | Profile opens with the photo in the sidebar; registry avatar `photo`; one `profile_photo` row (id 1, `image/jpeg`, 256x256) |
| PHOTO-03 | P1 | E2E | Picker > Add profile "Ola": choose photo, Esc in the crop dialog, then choose again and Use photo, Create profile | Esc closes only the crop dialog (form and name kept); the new profile shows the photo in the sidebar; registry avatar `photo`; picker: "Ola" tile with the photo, the other tile still Odi |
| PHOTO-04 | P1 | E2E | Settings: a `.gif`, a `.txt`, a PNG of 5 MB + 1 byte, a text file named `.png`, a truncated PNG; then a valid PNG of exactly 5 MB (Cancel) | "Choose a PNG, JPEG or WebP image." (gif, txt), "The image is larger than 5 MB. Choose a smaller one.", "This image cannot be read. Choose another file." (both broken PNGs); no crop dialog, no photo choice, Save disabled; the 5 MB file opens the crop dialog; registry avatar unchanged and no `profile_photo` row |
| PHOTO-04b | P2 | E2E | Welcome screen in Polish: a `.txt`, a PNG over 5 MB, a broken PNG, then a valid PNG and Zaczynamy | "PNG, JPEG lub WebP, do 5 MB", "Wybierz zdjęcie…"; "Wybierz obraz PNG, JPEG lub WebP.", "Obraz jest większy niż 5 MB. Wybierz mniejszy.", "Nie można odczytać tego obrazu. Wybierz inny plik."; crop dialog "Przytnij zdjęcie" with "Położenie zdjęcia", "Powiększenie", "Anuluj", "Użyj zdjęcia"; then "Własne zdjęcie", "Zmień zdjęcie…", "Usuń zdjęcie"; the profile opens with the photo |
| PHOTO-05 | P1 | E2E | Saved photo; Settings > "Remove photo", Save; restart | Photo choice gone, "Odi, sage" selected, "Choose photo…" back; after Save registry `odi-sage`, Odi in the sidebar and on the tile; no `profile_photo` row |
| PHOTO-06 | P1 | E2E | Saved photo (row present); Settings > "Odi, blue" (photo still offered, can be re-selected), Save; restart | Before Save "Own photo" stays a choice; after Save registry `odi-blue`, Odi in the sidebar, the photo choice is gone, no `profile_photo` row, Odi on the tile |
| PHOTO-07 | P1 | E2E | Saved photo; export from the tile menu (`BBB_E2E_DIALOG_PATH`); Import profile with that file as "Photo copy" | The `.bbb` has the `profile_photo` row; import dialog shows "Own photo" selected with the photo; new tile with the photo; registry avatar `photo`; the copy opens with the photo in the sidebar; both databases have the JPEG row |
| PHOTO-08 | P1 | E2E | Welcome screen with a 2400x1800 PNG | Stored row: `image/jpeg`, JPEG signature, frame 256x256, size under 128 KB (limit 512 KB) |
| PHOTO-09 | P2 | E2E | 960x640: welcome screen with the crop dialog, then with a chosen photo; Add profile with the crop dialog and a chosen photo | Crop dialog inside the viewport, title, circle, Zoom, Cancel and Use photo reachable and not covered; welcome: name, photo choice, Change / Remove photo, hint, Let's go and Import profile reachable; Add profile: heading, name, photo row, language, Cancel and Create profile reachable; no horizontal scroll |
| PHOTO-10 | P2 | E2E | `rename_profile` called directly (Tauri invoke) with text bytes, a GIF header, JPEG-signature data of 512 KB + 1 byte, `photo` without data; then 512 000 bytes with a JPEG signature | `photo_invalid`, `photo_invalid`, `photo_too_large`, refused; registry unchanged; the last call is accepted and stored as `image/jpeg` |
| PHOTO-11 | P2 | E2E | Profile "Anna Nowak" with a photo; the `profile_photo` row deleted while the app is closed (like restoring an older backup); start | Tile and sidebar show the initials "AN", no image |
| PHOTO-12 | P3 | M | Photo in dark theme; a portrait and a WebP photo; drag feel | Round, sharp, cropped where placed |

### 5.19 Properties (BBB-032, ADR-0008, ADR-0014)

Source: `docs/spec/features.md` "Properties (BBB-032)", `docs/spec/data-model.md` (assets), log 2026-11-28 (BBB-032). Polish UI unless the case says English. Test data is fictional (no real addresses). PROP-10 seeds an `asset_valuations` row with `node:sqlite` while the app is closed (written before the valuations UI of BBB-033, section 5.20). Backend rules that the UI cannot reach (negative price, invalid date, unknown currency) are checked by calling the Tauri command directly, as in PHOTO-10.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PROP-01 | P2 | E2E | Module off: sidebar; Settings > Modules > Properties on; then off with the Properties page open (browser back to it); "Przejdź do Ustawień"; on again | Off: no "Nieruchomości" item (6 links). On: item appears at once, without a restart, between "Konta i kursy" and "Import"; route shows h1 "Nieruchomości". Off: item disappears at once; the route shows the "module is off" note with a link to Settings instead of the list and no add button; the link opens Settings |
| PROP-02 | P2 | E2E | Module on, no properties; open the add dialog | Empty state "Dodaj pierwszą nieruchomość" with text and an add button; no group, no "Pokaż zarchiwizowane"; dialog "Dodaj nieruchomość" (modal) with Name focused, kind "Nieruchomość", use "Na wynajem", currency = base (PLN), date, price and notes empty |
| PROP-03 | P1 | E2E | Add "Mieszkanie Wrocław" (real estate, rental, 2019-03-15, 450 000 PLN, notes), "Garaż" (other, rental, no date and price), "Dom nad jeziorem" (real estate, own use, 2010-06-01, 250 000,50 EUR), "Altana" (own use, date only), "Działka" (own use, price only) | Toast "Zapisano nieruchomość." each time; empty state gone; groups "Na wynajem" then "Do własnego użytku"; rows sorted by name (Garaż, Mieszkanie Wrocław; Altana, Dom nad jeziorem, Działka); columns (BBB-035) rental: Nazwa, Wartość (BBB-033: "Dodaj wycenę" while there is no valuation), Przychody, Koszty, Wynik, actions; own use: Nazwa, Wartość, Koszt utrzymania, actions; kind and notes under the name ("Nieruchomość · 52 m2, 3 pokoje", "Inne"); below them the purchase line "Zakup: 15.03.2019 · 450 000 zł", "Zakup: 01.06.2010 · 250 000,50 €", only the filled part ("Zakup: 01.05.2020", "Zakup: 80 000 zł"), no line when both are empty (Garaż); row actions "Edytuj: …" and "Archiwizuj: …" |
| PROP-04 | P1 | E2E | Edit "Mieszkanie Wrocław": check prefilled values; edit "Garaż": new name, own use, date, price, notes | Dialog "Edytuj nieruchomość" with every stored value; after Save toast, the renamed property moves to "Do własnego użytku" with the new values; the old name is gone; saving a property under its own name is allowed |
| PROP-05 | P2 | E2E | Validation: empty name; name of spaces only; duplicate name in another case; duplicate of an archived property (add and rename); name over 80 characters; "-" in the price field | Empty: dialog stays open, nothing saved; spaces: "Podaj nazwę."; duplicates: "Nieruchomość o tej nazwie już istnieje (także wśród zarchiwizowanych)." (role alert), dialog stays open, nothing saved; name input stops at 80 characters; the price mask ignores "-" |
| PROP-05b | P2 | E2E | Backend: `create_asset` with a negative price, 2023-02-30, "2023-1-5", currency "XYZ", kind "vehicle" with role "rental", empty name; `update_asset` to a taken name | `invalid_purchase_price`, `invalid_date`, `invalid_date`, `unknown_currency`, `invalid_asset_role`, `name_required`, `asset_name_taken`; nothing is stored |
| PROP-06 | P1 | E2E | Archive "Garaż": dismiss the confirmation, then accept; archive the last active property | Confirmation names the property; dismiss: nothing changes, no toast; accept: row leaves the list, toast "Zarchiwizowano: Garaż.", "Pokaż zarchiwizowane (1)" (not pressed) appears; with no active property the empty state shows again |
| PROP-07 | P1 | E2E | "Pokaż zarchiwizowane (N)"; "Przywróć: …"; "Ukryj zarchiwizowane" | Group "Zarchiwizowane" after the active groups, columns Nazwa, Wartość, actions (no month figures, BBB-035), with the use under the name, the purchase line kept, and "Przywróć" instead of "Archiwizuj"; toggle reads "Ukryj zarchiwizowane" (pressed); restore: toast "Przywrócono: …", the property is back in its group with its values; the toggle disappears when nothing is archived |
| PROP-08 | P2 | E2E | Dialog: Esc, Cancel, click on the scrim, click inside the dialog; opened from the header button, the empty-state button and a row's Edit | Esc, Cancel and the scrim close without saving (typed name not stored); a click inside does not close; focus returns to the button that opened the dialog |
| PROP-09 | P1 | E2E | Properties (rental, own use, archived) and the module on; restart and open the profile | Module still on, sidebar item shown; the same groups, values and "Pokaż zarchiwizowane (1)"; the archived property can be restored |
| PROP-10 | P1 | E2E | English, account 1 000 PLN, property with a seeded valuation 500 000 PLN; archive it, then restore | Net worth 501,000 with the property; 1,000 after archiving; 501,000 after restoring |
| PROP-11 | P2 | E2E | English: module toggle, page, dialog, add, archive and restore | "Properties" item and h1; "Add your first property"; dialog "Add property" with Name, Kind (Real estate / Other), Use (Rental / Own use), Purchase date, Purchase price, Currency, Notes; group "Rental" with columns Name, Value, Income, Costs, Result, Actions; purchase line "Purchased: 15/03/2019 · PLN 450,000"; group "Archived" with columns Name, Value, Actions; toasts "Property saved.", "Archived: …", "Restored: …"; "Show archived (1)", "Hide archived"; duplicate error in English |
| PROP-12 | P2 | E2E | 960x640, Polish: list with ordinary names in two groups; then add a 72-character name and long notes in both groups; add dialog | Purchase line "Zakup: 30.09.2015 · 1 234 567,89 zł" under the long name; no horizontal page scroll and no horizontal scroll inside the tables; value button and row actions inside the viewport and not covered; dialog inside the viewport with the title, Name, Anuluj and Zapisz reachable and not covered |
| PROP-13 | P3 | M | Dark theme: list, archived rows, dialog | Readable; archived rows visibly muted |
| PROP-14 | P2 | E2E | TST-022. Add dialog with a typed name, focus on "Anuluj", press N; Esc; Esc | N opens Quick add over the property dialog; the first Esc closes only Quick add, the property dialog stays with the typed name; the second Esc closes it; nothing saved |

### 5.20 Property valuations (BBB-033, ADR-0008, ADR-0010)

Source: `docs/spec/features.md` "Valuations (BBB-033)" and "Latest value", `docs/spec/data-model.md` (asset_valuations, net worth), log 2026-11-28 (BBB-033). Tests live in `e2e/properties.spec.ts` and reuse its helpers. Polish UI unless the case says English. Net worth is read from the KPI bar of the current month (value on the last day of the month). Capitalised rows have no UI until BBB-037, so VAL-07 seeds them with `node:sqlite` while the app is closed; VAL-08 seeds EUR rates the same way. Backend rules the UI cannot reach (negative value, invalid date, unknown asset or valuation) are checked by calling the Tauri command directly, as in PROP-05b.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| VAL-01 | P1 | E2E | Property with a purchase date and price (2019-03-15, 450 000 PLN) and one without; open "Wyceny: …" from the value cell; Esc; open again and press "Dodaj" | Value cell "Dodaj wycenę"; modal dialog "Wyceny: <name>" with the form "Nowa wycena", "Data wyceny" focused and prefilled 2019-03-15, "Wartość (PLN)" prefilled 450 000; "Historia wycen" says "Brak wycen. Bez wyceny nieruchomość nie liczy się do majątku netto."; Esc saves nothing (no row, net worth 0 zł); Add: toast "Wycena zapisana.", row "15.03.2019 · Wycena · 450 000 zł", form back to today and an empty value; list "450 000 zł" / "z 15.03.2019"; net worth 450 000 zł. Property without a price: date today, value empty |
| VAL-02 | P1 | E2E | Add 2021-01-10 500 000, 2024-06-30 620 000, 2022-05-01 540 000,50 (out of order) | History newest first: 30.06.2024, 01.05.2022, 10.01.2021, each with "Edytuj wycenę z …" and "Usuń wycenę z …"; list "620 000 zł" / "z 30.06.2024"; net worth 620 000 zł; the purchase line under the name unchanged ("Zakup: 15.03.2019 · 450 000 zł") |
| VAL-03 | P1 | E2E | Edit 30.06.2024 to 650 000; edit it again and move the date to 2025-01-15; edit 10.01.2021, change both fields, "Anuluj edycję" | Form "Edytuj wycenę" with the row's date and value, buttons "Zapisz" and "Anuluj edycję" (no "Dodaj"); after Save toast, the row shows 650 000 zł, net worth 650 000 zł, form back to "Nowa wycena"; moving the date leaves one row 15.01.2025 and no 30.06.2024; Cancel editing changes nothing; list "650 000 zł" / "z 15.01.2025" |
| VAL-04 | P2 | E2E | Add on a date that has a valuation; move another valuation onto it; empty value; "-" typed; value 0; backend `save_asset_valuation` with -100, 2023-02-30, "2023-1-5", a taken date (add and move), an unknown original date, an unknown asset; `delete_asset_valuation` of an unknown date | "Wycena z tą datą już istnieje. Zmień ją na liście poniżej." (role alert) for add and move, history unchanged; empty value: browser required check, nothing saved; the mask drops "-"; 0 is saved ("0 zł"); backend: `invalid_valuation_value`, `invalid_date` (twice), `valuation_date_taken` (twice), `not_found` (three times); stored rows unchanged |
| VAL-05 | P1 | E2E | Two valuations; delete the newest; Undo; delete it again, add a new one on the same date, then Undo; delete all | No confirmation; toast "Usunięto wycenę z 30.06.2024." with "Cofnij"; row gone, net worth falls to the older value while the dialog stays open; Undo: "Przywrócono.", row, list value and net worth back; Undo after the date was taken again: "Tego nie można już cofnąć.", the new row stays; with no rows the empty text shows, net worth 0 zł, list "Dodaj wycenę" |
| VAL-06 | P1 | E2E | Valuation 2024-01-01 500 000 and one on the 1st of the month after next, 700 000 | Both listed, the future one first; net worth of the current month 500 000 zł; the list shows the latest row over all dates, "700 000 zł" / "z <future date>" (data-model: `list_assets` value over all dates) |
| VAL-07 | P1 | E2E | Manual 2024-01-01 500 000 via UI; seeded capitalised rows +2 000 (2023-06-01), +1 000 (2024-01-01, same day), +18 500 (2024-06-01), +50 000 (future); second property with only capitalised +3 000 and +2 000,50; restart; then edit the manual value to 600 000 | History newest first, manual before capitalised on the same date, capitalised rows with the badge "Zwiększa wartość", "+<amount>" and no edit or delete buttons; only the manual row has the two buttons; net worth 518 500 + 5 000,50 = 523 500,50 (shown rounded); second property "5000,50 zł" / "z 01.04.2025" (Polish format has no group separator below 10 000); list value of the first property includes the future increment (568 500 zł); after the edit net worth 623 500,50 and list 668 500 zł |
| VAL-08 | P1 | E2E | English; account 1 000 PLN; EUR property with a valuation 100 000 EUR on 2024-01-01 (form label "Value (EUR)"); seeded EUR rates 4.00 (2024-01-01), 4.25 (today), 9.00 (future); restart | Net worth PLN 426,000 (1 000 + 100 000 x 4.25: the rate for the day, not the future one); list "€100,000" / "as of 01/01/2024" |
| VAL-09 | P2 | E2E | Property with a valuation; archive it; show archived; open its valuations from the archived row; add and edit a valuation; Close; restore | Net worth drops to 0 zł after archiving (archived today, the month end is after it); the archived row has the value button with "500 000 zł" / "z 01.01.2024"; add and edit work; focus back on the archived row's value button; list shows the new value; net worth stays 0 zł until restore, then 520 000 zł |
| VAL-10 | P2 | E2E | Open the dialog, type a value, Esc; open, type, click inside, click the scrim; open, "Zamknij" | Hint "Wartość to ostatnia wycena. …" shown; Esc, scrim and Close close the dialog and nothing is saved; a click inside does not close; focus returns to the value button each time; reopened form is reset |
| VAL-11 | P1 | E2E | Two valuations (one with grosze); restart | Net worth, list value "620 000,25 zł" / "z 30.06.2024" and history kept; delete still works after the restart |
| VAL-12 | P2 | E2E | English: column, value button, dialog, add, date taken, edit, delete with Undo | Column "Value"; "Add valuation"; dialog "Valuations: <name>", form "New valuation", "Valuation date", "Value (PLN)", "Valuation history", "No valuations yet. Without one the property does not count towards net worth.", hint "The value is the latest valuation. …"; "Add", "Valuation saved.", row "15/03/2019 · Valuation · PLN 450,000"; "A valuation with this date already exists. Change it in the list below."; "Edit valuation of 15/03/2019", form "Edit valuation" with "Save" and "Cancel editing"; "Delete valuation of 15/03/2019", toast "Valuation of 15/03/2019 deleted." with "Undo", "Restored."; list "PLN 450,000" / "as of 15/03/2019"; net worth PLN 450,000 |
| VAL-13 | P2 | E2E | 960x640, Polish: 72-character name, purchase price 1 234 567,89, four valuations up to 9 999 999,99; a second group with long notes | Dialog inside the viewport with no horizontal overflow; heading, both fields, Add, the row icon buttons and Close reachable and not covered; the list has no horizontal page or table scroll, value buttons and row actions inside the viewport and not covered |
| VAL-14 | P3 | M | Dark theme: value cell, dialog, the "Zwiększa wartość" badge, the row being edited | Readable; the badge and the highlighted row stand out |
| VAL-15 | P2 | E2E | TST-022. Valuations dialog with a typed value, focus on "Zamknij", press N; Esc; Esc | N opens Quick add over the valuations dialog; the first Esc closes only Quick add, the valuations dialog stays with the typed value; the second Esc closes it; nothing saved |

### 5.21 Property field on transactions (BBB-034, ADR-0007, ADR-0008, ADR-0014)

Source: `docs/spec/features.md` "Property field (BBB-034)" and Month view, `docs/spec/data-model.md` (transaction_lines asset rules), log 2026-11-28 (BBB-034). Tests live in `e2e/asset-field.spec.ts`. English UI unless the case says Polish. Properties are created and archived by calling `create_asset` / `set_asset_archived` directly (the Properties page itself is covered by 5.19); the module is switched in Settings. Backend rules the UI cannot reach are checked by calling `create_transaction` / `update_transaction` directly, as in PROP-05b. Stored `asset_id` values are read with `node:sqlite` after closing the app.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PASSET-01 | P1 | E2E | Field gating: module off with an active property; module on with no property; only a vehicle asset; only an archived property; one active property; a second property | No "Property" field while off, with no property, with only a vehicle or only an archived property (expense and income); with an active property the expense and the income show the select "Property" below the category chips and above the account, default "No property"; options "No property" then the active properties sorted by name; archived ones are not offered |
| PASSET-02 | P2 | E2E | Transfer tab; back to Expense | Transfer has no property field; Expense shows it again |
| PASSET-03 | P1 | E2E | Save an expense with "Flat" and an income with "House", and one expense without a property | Month rows read "Bills · Flat", "Salary · House" and "Food" (nothing added without a property); stored `asset_id` matches |
| PASSET-04 | P1 | E2E | Edit the expense with "Flat": change only the description; then change the property to "House"; then to "No property" | Edit dialog shows "Flat" selected; description change keeps "Flat"; then the row shows "· House"; then only the category |
| PASSET-05 | P1 | E2E | Single line with "Flat", Split, add a third line, line 2 "House", line 3 none; save; edit; change line 2 to none; Unsplit in a new dialog after changing line 1 | Line 1 takes "Flat", lines 2 and 3 start with "No property" ("Line N property" selects); Month row "3 lines · Flat, House" (distinct names in line order); edit loads each line's property; after the change "2 lines" row reads "· Flat"; leaving split keeps line 1's property in the single select |
| PASSET-06 | P1 | E2E | Description suggestion: history "Water bill" (Bills, Flat), later "Water bill" (House), "Gas bill" (Bills, Flat), "Bread" (Food, none); type the full description without picking; pick "Water bill"; then pick "Gas bill"; then "Bread" | Typing alone fills nothing; picking fills category Bills and the property of the newest "Water bill" (House); a second pick before touching the field replaces it (Flat); a suggestion without a property leaves "No property" |
| PASSET-07 | P1 | E2E | No overwrite: choose "Flat", pick the "Water bill" suggestion (House); choose House then "No property", pick it; "Add another" (Ctrl+Enter), then pick it; edit a transaction that has "Flat" and pick it; edit one without a property and pick it | The user's choice stays (Flat; No property); after "Add another" the field is reset to "No property" and the suggestion fills House again; an edited transaction keeps "Flat"; an edited transaction without a property gets House; after the first pick focus is on the description and Esc closes the dialog (TST-022) |
| PASSET-08 | P1 | E2E | Archived property: "Rent" saved with "Flat"; archive Flat; new dialog (only Flat exists); edit "Rent"; change the amount and save; add "House"; new dialog; edit "Rent", move to House, save, edit again; a suggestion whose property is archived | New dialog has no field while only the archived property exists; the edit shows the field with "Flat (archived)" selected and saves without error, the row keeps "· Flat"; a new dialog offers only "No property" and "House"; after moving to House the archived option is no longer listed; picking a suggestion of a transaction with an archived property leaves "No property" |
| PASSET-09 | P1 | E2E | Errors: Flat archived while the dialog is open, then Save with Flat; backend `create_transaction` with an unknown asset, an archived asset (single and split), `update_transaction` adding an archived asset to a transaction without it, and an update of a transaction that already has it | Alert "This property is archived. Restore it in Properties or choose another one.", dialog stays open with Save focused and Esc closes it (TST-022), nothing saved; backend `unknown_asset`, `asset_archived` (three times), the last update succeeds; no extra transaction stored |
| PASSET-10 | P1 | E2E | Module off with transactions that have properties (single "Flat", split "Flat" + "House"): Month rows; edit the single one (amount) and the split (line amounts); a new transaction from the suggestion "Rent"; module on again; database | Off: rows show no property, edit dialogs have no property selects; saves keep the stored properties; the suggestion fills no property (stored `asset_id` null); on again: rows "Bills · Flat" and "2 lines · Flat, House", edit shows Flat |
| PASSET-11 | P2 | E2E | Keyboard: Tab from the last category control; Shift+Tab; Ctrl+Enter with a property, then Enter | Tab order category -> Property -> account; Shift+Tab back; Ctrl+Enter saves, keeps the dialog, resets the property to "No property" and focuses the amount; Enter saves and closes; both rows show their property |
| PASSET-12 | P2 | E2E | Polish: field, split, Month row, archived option, error | "Nieruchomość" with "Bez nieruchomości"; split selects "Nieruchomość pozycji 1/2"; row "2 pozycje · Mieszkanie, Dom" and "Rachunki · Mieszkanie"; archived while the dialog is open: "Ta nieruchomość jest zarchiwizowana. Przywróć ją w Nieruchomościach albo wybierz inną.", "Zapisz" focused, Esc closes (TST-022); edit shows "Mieszkanie (zarchiwizowana)" |
| PASSET-13 | P3 | E2E | 960x640 (viewport emulation): single line with the Property field and Repeat; four split lines with property selects and Repeat | Title and Save inside the viewport and not covered, also after scrolling the middle to the bottom; only the middle part may scroll; no horizontal overflow; every line's category, property, amount and remove button inside the dialog |
| PASSET-14 | P3 | M | Dark theme: property select and the " · <property>" part of the Month row | Readable |

### 5.22 Property month figures (BBB-035, ADR-0006, ADR-0008)

Source: `docs/spec/features.md` "Month figures (BBB-035)" and the Properties acceptance criteria, `docs/spec/data-model.md` "Property month figures" and `line_values`, log 2026-11-29 (BBB-035). Tests live in `e2e/property-month.spec.ts`. English UI unless the case says Polish; base currency PLN. Properties, categories, accounts, rates and transactions are created by calling the Tauri commands directly (`create_asset`, `create_category`, `create_account`, `set_rate`, `create_transaction`); the page is then opened from the sidebar. Figures are read per column header of each group table. Data the app cannot write (a category without a class, a transfer carrying a line, a transfer part of a split) is seeded with `node:sqlite` while the app is closed. "This month" is the month of the run; dates are relative to it. The changed columns of the list (purchase line instead of the purchase columns) are covered by PROP-03, PROP-07, PROP-11 and PROP-12.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PMON-01 | P1 | E2E | Rental "Flat A": income 2 000 + 500 (one on the 1st), Bills 300, Housing 150,40; rental "Garage" without lines | "Month: <this month>" under the title; columns Name, Value, Income, Costs, Result, Actions; Flat A: PLN 2,500 / PLN 450 / +PLN 2,050 (whole units), no outlays line; Garage: PLN 0 / PLN 0 / PLN 0; cards Rental income PLN 2,500, Rental costs PLN 450 ("excluding capital outlays"), Rental result +PLN 2,050, no Cost of living card |
| PMON-02 | P1 | E2E | Own-use "Family home": Bills 200, Housing 100, a category "Garden" whose class is NULL (seeded) 50, an income 1 000 on the home; restart | Columns Name, Value, Cost of living, Actions; no Rental group; cost of living PLN 350 (the class-less category counts as operating); the income is not shown in the row; only the Cost of living card, PLN 350 |
| PMON-03 | P1 | E2E | Split expense: Bills 300 Flat A, Bills 200 Home, Food 100 no property, Housing 70 Flat B; split income: 1 000 Flat A, 400 Flat B, 250 no property; a 333 expense without a property; Bills 120 on own-use Cottage | Flat A 1,000 / 300 / +700; Flat B 400 / 70 / +330; Home 200; Cottage 120; lines without a property not counted anywhere; cards in the order Rental income, Rental costs, Rental result, Cost of living, each equal to the sum of the rows (1,400 / 370 / +1,030 / 320) |
| PMON-04 | P1 | E2E | EUR rate 4,30 from the 1st; EUR account; income 1 000 EUR on Flat A, Bills 100 PLN; then the rate of the same day changed to 5,00 and an expense 100 EUR added | First: income PLN 4,300, result +PLN 4,200; after the rate change the old income stays PLN 4,300 (stored `rate_to_base`), the new expense counts at 5,00 (costs PLN 600, result +PLN 3,700); cards match |
| PMON-05 | P1 | E2E | Capital category "Renovation": Flat A income 2 500, Bills 300, Renovation 5 000 (split with Bills 40 on Flat B); own-use Home Renovation 1 200 only | Flat A costs PLN 300, small line "outlays PLN 5,000" under the costs, result +PLN 2,200; Flat B costs PLN 40, result −PLN 40, no outlays line; Home cost of living PLN 0 with "outlays PLN 1,200"; cards Rental costs PLN 340, Rental result +PLN 2,160, Cost of living PLN 0; the note under the tables mentions capital outlays |
| PMON-06 | P1 | E2E | Flat A Bills 300; a transfer created through the backend with a line on Flat A (lines are dropped); seeded: a transfer with a line on Flat A (900), an expense with a normal line 300 and a transfer part (`to_account_id`) 200 on Flat A; restart | Costs PLN 600 (300 + 300), income PLN 0, result −PLN 600; no transfer amount counts; cards match |
| PMON-07 | P1 | E2E | Lines this month (Flat A income 2 000, Home Bills 200) and last month (Flat A income 1 800, Housing 2 300, Home Bills 250); KPI "Previous month", "Next month" twice, "Previous month" | Label follows the KPI month ("Month: <month>"); last month: Flat A 1,800 / 2,300 / −PLN 500, Home PLN 250, cards match; next month: all PLN 0; back to this month: the first figures again |
| PMON-08 | P1 | E2E | Flat A lines on the 1st and the last day of this month, on the last day of the previous month and the 1st of the next month | This month: income 1,200, costs 70, result +1,130 (both boundary days included); previous month only its lines (5,000 / 600); next month only its lines (7,000 / 800) |
| PMON-09 | P1 | E2E | Flat A, Flat B (rental), Home (own use) with lines; archive Flat B; show archived; archive Home; restore Flat B; archive both rental properties | After archiving Flat B its row is gone and the rental cards drop (income 1,600 to 1,000; costs 100 to 0); the Archived group has columns Name, Value, Actions and no figures; archiving the only own-use property hides the Own use group and the Cost of living card; restore brings the figures and totals back; with no active property the empty state shows and the summary is gone |
| PMON-10 | P2 | E2E | No property; one own-use property; then a rental one; then the own-use one archived | No summary region without properties; only "Cost of living" with an own-use property; all four cards with both roles (Rental costs hint "excluding capital outlays"); only the three rental cards after archiving |
| PMON-11 | P2 | E2E | Flat loss: income 500, costs 700; Flat gain: income 900; then Bills 1 000 on Flat gain | Results "−PLN 200" in the expense colour (orange, `--expense`) and "+PLN 900" in the income colour (green, `--income`); card Rental result +PLN 700, then −PLN 300 in orange |
| PMON-12 | P1 | E2E | On the Properties page: Quick add from the sidebar, expense 120 Bills with property Flat A; Quick add opened with the N key, income 800 Rent with Flat B; Quick add without a property; edit Flat A to own use | Each save updates the rows and the cards without leaving the page (Flat A costs 120, result −120; Flat B +800; totals 800 / 120 / +680); the transaction without a property changes nothing; after the edit Flat A moves to Own use with cost of living PLN 120 and the cards recompute (Rental costs PLN 0, Cost of living PLN 120) |
| PMON-13 | P2 | E2E | Polish: rental Mieszkanie (income 2 500, Rachunki 450,40, Remont 5 000 capital), Lokal (Rachunki 200), own-use Dom (Rachunki 12 000); then "Poprzedni miesiąc" | "Miesiąc: <Polish month> <year>"; columns Nazwa, Wartość, Przychody, Koszty, Wynik and Nazwa, Wartość, Koszt utrzymania; "2500 zł" / "450 zł" / "+2050 zł" with "nakłady 5000 zł"; Lokal "−200 zł"; Dom "12 000 zł"; cards "Przychody z najmu", "Koszty najmu" ("bez nakładów inwestycyjnych"), "Wynik najmu", "Koszt utrzymania"; the note starts "Kwoty za wybrany miesiąc w walucie bazowej"; previous month all "0 zł" |
| PMON-14 | P2 | E2E | English: rental City flat with only a capital line 1 234,56; own-use Lake house without lines | "Month: <month>"; English columns; "outlays PLN 1,235" under costs PLN 0, result PLN 0; cards Rental income, Rental costs ("excluding capital outlays"), Rental result, Cost of living; English note about capital outlays |
| PMON-15 | P3 | E2E | 960x640, Polish: 72-character rental and own-use names with long notes and purchase lines, a valuation 9 999 999,99; amounts up to 9 999 999,99 (income, costs, capex, a −10 000 000 result) | No horizontal page scroll, no horizontal scroll in the tables, no clipped figure cell or summary card; month label and all four cards inside the viewport; value buttons, Edit and Archive inside the viewport and not covered; result and cost of living cells reachable |
| PMON-16 | P3 | M | Dark theme: summary cards, positive and negative results, the outlays line, the note | Readable; green and orange distinguishable |

### 5.23 Property detail page (BBB-036, ADR-0006, ADR-0008)

Source: `docs/spec/features.md` "Asset detail" (BBB-036 part and the Properties acceptance item), `docs/spec/data-model.md` "Asset yield" and "Property detail", log 2026-11-29 (BBB-036, BBB-035). Tests live in `e2e/property-detail.spec.ts`. English UI unless the case says Polish; base currency PLN. Data is created by calling the Tauri commands directly (`create_asset`, `save_asset_valuation`, `create_category`, `create_account`, `set_rate`, `create_transaction`, `set_asset_archived`); the page is opened from the property name in the list, or (unknown id, module off) by an in-app link to `/properties/<id>`. "M" is the month of the run, the period is M-11 .. M; dates are relative to it. Matrix cells are read per column (accessible month name) and row header; "–" means zero. Data the app cannot write (a transfer carrying a line, a transfer part of a split) is seeded with `node:sqlite` while the app is closed. The list itself (the name now a link) stays covered by 5.19 to 5.22.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PDET-01 | P1 | E2E | Rental "Flat A" (notes, purchase 2019-03-15, 450 000) and own-use "Home", no lines; click "Flat A" in the list; "Back to properties"; click "Home"; back | The name is a link; h1 "Flat A", line "Rental · Real estate · 52 m2 · Purchased: 15/03/2019 · PLN 450,000", "Period: <M-11> – <M>" with "12 months up to the month selected at the top"; cards (region "Period summary") Income, 12 months PLN 0 ("on average PLN 0 a month"), Operating costs, 12 months PLN 0 ("excluding capital outlays"), Result, 12 months PLN 0 ("income − costs"), Yield "–" ("Add a valuation to calculate the yield."); "Result month by month" with "categories × months, amounts in PLN" and "No income or costs assigned to this property in this period." (no table); "Capital outlays" with its hint and "No capital outlays in this period."; "Cost comparison" with its hint, columns Property, Average / month, Total, 12 months, rows Flat A "(this property)" and Home; back leads to the list; Home: "Own use · Real estate", cards "Cost of living, <M>", "Average per month" ("12-month costs / 12"), "Total costs, 12 months", "Value" "–" ("no valuation"), heading "Cost of living month by month" |
| PDET-02 | P1 | E2E | Flat A lines on the 1st of M-11 and the last day of M (counted), on the last day of M-12 and the 1st of M+1 (not counted); KPI "Previous month", then "Next month" twice | Period label and the 12 month columns follow the KPI month; M: income 1,200, costs 70, result +1,130 with the boundary lines in their columns; M-1: period M-12 .. M-1, 6,000 / 630 / +5,370; M+1: period M-10 .. M+1, 7,200 / 840 / +6,360 |
| PDET-03 | P1 | E2E | Flat A: Rent in M-11, M-6, M (two lines), Parking in M-6, Bills 300,40 and 1 200, Housing 2 500 (loss month); Flat B and a line without a property in the same months | Columns Category, 12 months, Total; rows Parking, Rent, Total income, Bills, Housing, Total costs, Result (income first, then by name), per-month whole units, "–" for zero, Result signed (+1,700 / +950 / −2,500 / +2,500, total +2,650); cards Income PLN 6,650 ("on average PLN 554 a month"), costs PLN 4,000, result +PLN 2,650 in green; Flat B's page shows only its own lines |
| PDET-04 | P1 | E2E | Own-use EUR "Home" with a valuation 250 000 EUR (2024-01-01): Bills in M-11 and M, Housing in M-5, an income line, a capital "Roof"; own-use "Cottage" without anything; follow the comparison links | Matrix "Cost of living month by month": Bills, Housing, Cost of living (1,450), no income row, no Result; cards "Cost of living, <M>" PLN 250, Average per month PLN 121 (1 450 / 12), Total costs PLN 1,450, Value "€250,000" ("valuation as of 01/01/2024", property currency); the roof only in Capital outlays; Cottage: zeros, Value "–" ("no valuation"), empty matrix text; the link back to Home works |
| PDET-05 | P1 | E2E | Split expense (Bills Flat A, Bills Home, Food no property, Housing Flat B) and split income (Flat A, Flat B, no property) | Each page shows only its own parts (Flat A Rent 1,000 / Bills 300 / +700; Flat B 400 / 70 / +330; Home Bills 200); Food and the unassigned income nowhere |
| PDET-06 | P1 | E2E | EUR rate 4,30; EUR income 1 000 on Flat A in M-1, Bills 100 PLN; then the rate of the same date set to 5,00 and an EUR expense 100 added | Rent 4,300 stays after the rate change (stored `rate_to_base`); Bills 600 (100 + 100 x 5,00); result +3,700; cards match |
| PDET-07 | P1 | E2E | Flat A Bills 300 in M-4; a transfer through the backend with a line on Flat A; seeded transfer line 900 and a split with a transfer part 200; restart | Only Bills 600 in M-4 (300 + 300); no other category; result −600; cards income 0, costs 600 |
| PDET-08 | P1 | E2E | Capital "Renovation" on Flat A: "New kitchen" 5 000 (M-2), one without a description 1 234,56 (M-7), "Windows" 800 split with Bills 40 (M-1), "Old roof" on the last day of M-12; Flat B outlay | Matrix without Renovation (costs 340, result +1,660); table Date, Description, Amount newest first: Windows / New kitchen with "Renovation" below, then "Renovation" alone (PLN 1,235); footer Total PLN 7,035; Old roof and Flat B's outlay not listed; comparison Flat A 28 / 340, Flat B 0 / 0 |
| PDET-09 | P1 | E2E | Flat A valuations 300 000 (2024-01-01), 400 000 (15th of M-11), 1 000 000 (1st of M+1); income 30 000, Bills 6 800, capital 50 000 in the period; then KPI "Next month" | Yield 5.8% (23 200 / 400 000), hint "12-month result / value PLN 400,000 as of <date>"; the valuation after the period end is not used; the capital line does not change the result; at M+1 the period ends after the 1 000 000 valuation: 2.3%, hint with PLN 1,000,000 and its date |
| PDET-10 | P1 | E2E | Flat A with a result and no valuation; then a valuation of 0; EUR "Euro flat" with 100 000 EUR and no EUR rate; then EUR rates 4,00 (1st of M-11) and 9,00 (1st of M+1) | "–" with "Add a valuation to calculate the yield." (no valuation and value 0); "–" with "No EUR rate, the yield cannot be calculated."; with rates 5.0% (20 000 / 400 000: the rate on the last day of the period, not the later one), hint "… value €100,000 as of 01/01/2024" |
| PDET-11 | P1 | E2E | Flat A (Bills 300 in three months, capital 10 000, a line on the last day of M-12, income), Flat B (1 000), own-use Home (3 000), Garage (none), archived Old flat (7 000), a vehicle; open Flat A, follow the link to Home; then the list for M .. M-11 | Comparison rows Home 250 / 3,000, Flat B 83 / 1,000, Flat A "(this property)" 75 / 900, Garage 0 / 0, sorted by total, roles under the names; no Old flat, no vehicle; other names are links, this one is not; on Home's page Home is marked and Flat A is a link; the list's monthly costs over the 12 months sum to the same totals |
| PDET-12 | P2 | E2E | Archived "Old flat" with Bills 1 200; open it from "Show archived (1)"; follow the link to Flat A | The archived name is a link; the page shows its matrix and cards; its comparison has Old flat "(this property)" 100 / 1,200 and Flat A 20 / 240; Flat A's comparison has only Flat A |
| PDET-13 | P2 | E2E | `/properties/<unknown id>`, `/properties/<vehicle id>`, back link, a valid id | "This property does not exist." with the back link and no cards; the vehicle page the same; back leads to the list; the valid id opens the page |
| PDET-14 | P2 | E2E | Open a detail page; module off; open `/properties/<id>`; "Go to Settings"; module on again | The same note as the list ("The Properties module is off. …") with "Go to Settings"; no h1 of the property, no cards; the link opens Settings; on again the page shows |
| PDET-15 | P1 | E2E | On the detail page: Quick add with N (Bills 120, Flat A), sidebar Add (income 800, Flat A), then an expense 55 on Flat B | Each save updates the matrix and cards without leaving the page (Bills 120 in M; result +680); the Flat B expense only changes Flat B's comparison total (PLN 55) |
| PDET-16 | P2 | E2E | Polish: rental Mieszkanie (Czynsz najmu 15 000 in M-10 and M, Rachunki 6 800, Remont 5 000, valuation 400 000), own-use Dom; follow the link to Dom; "Poprzedni miesiąc"; back | "Na wynajem · Nieruchomość · 52 m2"; "Okres: <M-11> – <M>" (Polish month names) with "12 miesięcy do miesiąca wybranego na górze"; cards "Przychody, 12 mies." 30 000 zł ("średnio 2500 zł miesięcznie"), "Koszty operacyjne, 12 mies." 6800 zł, "Wynik, 12 mies." +23 200 zł, "Rentowność" 5,8% ("wynik 12 mies. / wartość 400 000 zł z <date>"); matrix "Wynik miesiąc po miesiącu" with Kategoria, Polish months, Razem, rows Przychody razem, Koszty razem, Wynik; "Nakłady inwestycyjne" Data, Opis, Kwota, footer Razem; "Porównanie kosztów" Nieruchomość, Średnio / mies., Razem, 12 mies., "(ta nieruchomość)"; Dom: "Koszt utrzymania, <M>", "Średnio za miesiąc", "Koszty razem, 12 mies.", "Wartość" "–" ("brak wyceny"), "Koszty utrzymania miesiąc po miesiącu", both empty texts; back "Wróć do listy nieruchomości" |
| PDET-17 | P2 | E2E | 960x640, Polish: 72-character names, long notes, long category names, amounts up to 9 999 999,99 in all 12 months, a long capital description | No horizontal page scroll and no overflow in the page containers, cards, capital outlays and comparison cells; the matrix scrolls inside its container; scrolled to the end, every row header stays at the left edge and is not covered, and the Razem column is reachable; back link, period and cards inside the viewport |
| PDET-18 | P3 | M | Dark theme: cards, matrix (sticky column while scrolling, subtotal rows, signed results), comparison bars and the highlighted row | Readable; the highlighted row and green / orange results distinguishable |

### 5.24 Capitalised capex (BBB-037, ADR-0006, ADR-0008)

Source: `docs/backlog.md` BBB-037 ("A capital expense on a rental property can be marked "increases value" and is added to its valuation"), `docs/spec/features.md` "Increases property value (BBB-037)" under Quick add, "Valuations (BBB-033)", "Value on a day" and the detail page "Capital outlays", `docs/spec/data-model.md` (capitalised amounts, currency of an increment, value increase rules, net-worth decomposition), log 2026-11-29 (BBB-037). Tests live in `e2e/capex-value.spec.ts`. English UI unless the case says Polish; base currency PLN; account PKO with 1 000 PLN; capital category "Renovation"; rental "Flat A" with a valuation 500 000 (2024-01-01) and own-use "Home". Flagged lines are written through Quick add or by calling `create_transaction` with `increases_asset_value`; values are read from the list Value cell, the valuations dialog, the KPI net worth of the current month, the detail cards and `list_asset_valuations`. Data written through commands does not refresh the KPI bar, so net worth is read after "Previous month" and "Next month".

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| CAPX-01 | P1 | E2E | Quick add: Renovation without a property, with Flat A, with Home; tick, then switch property or category away and back, or to "No property"; Income and Transfer tabs; split with the tick, line 2 Renovation + Flat A / Home, line 1 to Bills and back, Single category | Checkbox "Increases property value" only for Renovation + Flat A, unchecked by default, description "The amount is added to the valuation from the transaction date."; hidden for no property, own use, an operating category, income and transfer; every switch away clears the tick; split moves the tick to "Line 1 increases property value", line 2 gets its own checkbox only with a capital category and a rental property; leaving split keeps line 1's tick |
| CAPX-02 | P1 | E2E | Rent 52 000 and an unflagged Renovation "Paint" 1 000 this month; Quick add flagged "New kitchen" 20 000 today | Net worth unchanged (552 000 before and after: cash down, value up); KPI expenses include it (21 000); list "PLN 520,000" / "as of <today>"; history row "<today> · Increases value New kitchen · +PLN 20,000", no buttons; stored flag set; detail: costs PLN 0, yield 10.0% with "value PLN 520,000 as of <today>"; Capital outlays keep both lines, the flagged one with "increases value", plus the hint "An outlay marked “increases value” is added to the valuation."; the hint is not on the own-use page; Paint changes nothing |
| CAPX-03 | P1 | E2E | Split "Works" 16 000: Renovation 10 000 Flat A ticked, Renovation 5 000 Flat A not ticked, Bills 1 000; edit, tick line 2 | Stored flags per line; value 510 000 with one history row "+PLN 10,000"; net worth 495 000; detail costs 1 000 and both outlays listed, only the first with the badge; the edit loads line flags; after ticking line 2 two rows (+5 000 first, then +10 000), value 515 000 |
| CAPX-04 | P1 | E2E | Flagged 20 000 on the 10th of M-2; manual 600 000 on the same day; replaced by one the day before; manual 700 000 on the 1st of M-1; rent 70 000 in M and a flagged 30 000 on the 5th of M+1; detail, then "Next month" | 520 000; same day: 600 000 (the valuation includes the outlay; manual row before the capitalised one); day before: 620 000; later valuation supersedes: 700 000; the future outlay is in the list (730 000 as of its date) but not in the yield of M (10.0%, value 700 000); at M+1 9.6% with value 730 000; net worth 751 000 in both months |
| CAPX-05 | P1 | E2E | Same day: Floor 10 000, Doors 5 000, split Works 3 000 + 2 000 (both flagged) + Bills 500, one flagged 1 000 without a description | All count: 521 000; six history rows, capitalised newest line first, the one without a description shows its category |
| CAPX-06 | P1 | E2E | Flagged "Roof" 10 000 today; edit the amount to 15 000; untick; tick; delete; Undo | Edit shows the tick; 515 000; untick: 500 000 "as of 01/01/2024", net worth 486 000; tick again: 515 000; delete: no capitalised rows, net worth 501 000; Undo: "Restored.", the row and 515 000 back |
| CAPX-07 | P1 | E2E | EUR rate 4,00; EUR property "Berlin flat" 100 000 EUR; flagged 40 000 PLN (PLN account) and 2 000 EUR (EUR account); PLN Flat A flagged 1 000 EUR from the EUR account; then the EUR rate changed to 5,00; a USD property without a rate | Berlin "€112,000" (+€10,000 = 40 000 / 4, +€2,000); Flat A "PLN 504,000" (base amount at the stored rate); net worth 901 000; after the rate change Flat A stays 504 000 (stored `rate_to_base`), Berlin's PLN line becomes +€8,000 (property-currency rate on the transaction date, data-model); USD: `missing_asset_rate`, nothing stored; unflagged USD line saves; Quick add ticked on the USD property shows "The property's currency has no exchange rate for the transaction date. Add one under Accounts & rates." (role alert), the dialog stays open, nothing saved |
| CAPX-08 | P1 | E2E | Backend `create_transaction` with a flag on own use, Bills, no property, an income, a vehicle, a split with one own-use line; a transfer with a flagged line; `update_transaction` moving a flagged line to own use; Quick add ticked while Flat A becomes own use in the background, Save | `value_increase_not_allowed` (seven times), nothing stored; the transfer saves and adds no value; the UI shows "Only a capital outlay assigned to a rental property can increase its value." (role alert), the dialog stays open, nothing saved |
| CAPX-09 | P2 | E2E | Flagged "Kitchen" 20 000; Flat A to own use, back to rental; archive Flat A, edit "Kitchen" and change the amount to 25 000 | Own use: 500 000, no capitalised row (stops counting); rental again: 520 000; archived: the edit shows "Flat A (archived)" with the tick, saves without error, the flag stays and the increment is 25 000 |
| CAPX-10 | P1 | E2E | Flagged "Kitchen" via Quick add and a flagged split "Works"; module off; edit both (amount, description); module on | Off: no checkbox and no property select; the stored flags stay (Kitchen 25 000 flagged, Works line 1 flagged); on: the edit shows the tick; value 528 000 |
| CAPX-11 | P2 | E2E | Quick add flagged "Insulation" 1 000 from the 1st of M-2, Repeat every month; confirm both pending items | Three flagged lines (original and two copies), three increments, value 503 000 as of the 1st of M |
| CAPX-12 | P2 | E2E | Polish: Quick add on "Mieszkanie" with "Remont", split, history, detail of Mieszkanie and Dom, the stale-role error | "Zwiększa wartość nieruchomości" with "Kwota doliczy się do wyceny od dnia transakcji."; "Pozycja 1/2 zwiększa wartość nieruchomości"; history "Zwiększa wartość Nowa kuchnia" "+20 000 zł"; list "520 000 zł" / "z <date>"; detail hint "Wydatek oznaczony „zwiększa wartość” dolicza się do wyceny." and badge "zwiększa wartość" (not on Dom); error "Wartość nieruchomości może zwiększyć tylko nakład inwestycyjny przypisany do nieruchomości na wynajem."; a USD rental without a rate: "Brak kursu waluty nieruchomości z dnia transakcji. Dodaj go w Kontach i kursach." |
| CAPX-13 | P3 | E2E | 960x640: single line with a long property name, Repeat and the ticked checkbox; four flagged split lines | Title and Save inside the viewport and not covered, also after scrolling the body; no horizontal page or body overflow; the checkbox, its hint and every line's controls and checkbox inside the dialog body |
| CAPX-14 | P3 | M | Dark theme: checkbox and hint, the history badge with the description, the detail badge | Readable |

### 5.25 Property filter (BBB-038, ADR-0008, ADR-0014)

Source: `docs/backlog.md` BBB-038 ("Month view and dashboard can be filtered to one property"), `docs/spec/features.md` "Property filter (BBB-038)", Month (search scope, BBB-038 search note), Dashboard and "Show transactions (BBB-038)" under Asset detail, `docs/spec/data-model.md` "Property filter", log 2026-11-29 (BBB-038). Tests live in `e2e/property-filter.spec.ts`. English UI unless the case says Polish; base currency PLN; account PKO. Properties, categories, accounts, rates, budgets and transactions are created by calling the Tauri commands directly (`create_asset`, `set_asset_archived`, `create_category`, `create_account`, `set_rate`, `set_budget`, `create_transaction`); screens are then opened from the sidebar. "M" is the month of the run; month-view data sits on the 1st to 3rd of M, dashboard data in January and M of the current year. Month rows are read as description, category line, amount and the small lines under the amount; the dashboard as its four cards, the twelve monthly bars (their title "income / expenses"), the category list and the heat map.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| PFLT-01 | P1 | E2E | Module off; module on without a property; only a vehicle; only an archived property; then "Zebra house" (kind other) and "Barn" (real estate); module off again. Month view and dashboard each time | No "Property" select while off, without a property and with only a vehicle; with an archived property the select shows "All properties" (selected) and "Old flat (archived)"; then "All properties", "Barn", "Zebra house", "Old flat (archived)"; the select is not inside the "Kind filter" group; module off hides it on both screens |
| PFLT-02 | P1 | E2E | Day 1: "Tenant rent" 2 000 (Rent, Flat A), "Water bill" 300 (Bills, Flat B); day 2: "Groceries" Food 50, split "Utilities" Bills 120 Flat A + Bills 80 Flat B + Food 30 no property, split "Repairs" Bills 100 + Housing 50 both Flat A; day 3: transfer 100 PKO to Savings; Food budget 100. Filter Flat A; kind Expenses; then Flat B | Unfiltered chips All 6, Expenses 4, Income 1, Transfers 1. Flat A: rows Tenant rent (+PLN 2,000.00, "Rent · Flat A"), Utilities (−PLN 120.00, "part of PLN 230.00", "3 lines · Flat A, Flat B"), Repairs (−PLN 150.00, no "part of", "2 lines · Flat A"); no Groceries, no Water bill, no transfer; day totals −PLN 270.00 and +PLN 2,000.00 (only day 1 and day 2); chips All 3, Expenses 2, Income 1, Transfers 0; note "Only Flat A. The top bar and the side panel show the whole budget."; KPI bar income and expenses and the whole side panel (budget Food PLN 80 / PLN 100, account balances) unchanged. Expenses: Utilities and Repairs. Flat B with Expenses: Water bill −PLN 300.00 and Utilities −PLN 80.00 "part of PLN 230.00"; day totals −PLN 80.00, −PLN 300.00 |
| PFLT-03 | P1 | E2E | EUR rate 4,00; EUR account; split expense 150 EUR: Bills 100 EUR Flat A + Food 50 EUR no property; filter Flat A | Row −€100.00 with "≈ PLN 400.00" and "part of €150.00"; day total −PLN 400.00 (base currency, stored rate) |
| PFLT-04 | P2 | E2E | M: "Tenant rent" (Flat A), "Water bill" (Flat B), split Utilities (Flat A + Flat B), Groceries; M-2: "Old rent" Flat A, "Garage fee" Flat B. Search with module on, with the filter, then module off (filter Flat A still chosen before) | Module on, This month "flat b": Water bill and Utilities; All months empty: "Type a description, category, account, property or amount to search all months."; "flat a": Tenant rent, Utilities, Old rent under M and M-2; with Flat B: "flat a" only Utilities (−PLN 80.00, "part of PLN 200.00"), "rent" "Nothing matches the search.", "fee" Garage fee under M-2; This month "bills" only Water bill; Flat A, All months "rent": Tenant rent and Old rent, chips All 2, Income 2, Expenses 0, Transfers 0. Module off: no select, the filter is ignored (all four rows of M), "flat a" finds nothing in both scopes, All months hint "Type a description, category, account or amount to search all months.", "rent" finds Tenant rent and Old rent (descriptions) |
| PFLT-05 | P1 | E2E | Lines on Flat A and Flat B in M and M-1; Month: choose Flat A; Dashboard; Budget and back to Month; KPI "Previous month"; Dashboard: Flat B; Month; Clear on the month view; again Flat A and Clear on the dashboard | Clear button "Clear property filter" only while filtered; the dashboard opens with Flat A chosen and its note; the choice survives Budget and the month change (M-1 shows only Flat A's M-1 row); a choice on the dashboard shows on the month view; Clear: select back to "All properties" and focused, the button gone, the note empty, all rows back; the same on the dashboard |
| PFLT-06 | P2 | E2E | Flat A chosen; Switch profile and open the same profile; choose Flat A again; restart and open the profile | After reopening and after the restart: "All properties", no note, every row of M |
| PFLT-07 | P1 | E2E | January: Rent 2 000 Flat A, Bills 300 Flat A, Salary 5 000, Food 200; M: split Bills 120 Flat A + Food 80, "Flat B bills" 500 on Flat B, capital Renovation 1 000 Flat A, transfer 100. Dashboard unfiltered, Flat A, Flat B | Unfiltered: income PLN 7,000, expenses PLN 2,200 ("Including capital outlays: PLN 1,000"), balance +PLN 4,800, "savings rate 69%", net-worth card and "Net worth at month end" shown. Flat A: income PLN 2,000, expenses PLN 1,420 (with capital PLN 1,000), averages over the months with data, balance +PLN 580, "margin 29%"; no net-worth card or chart; note "Only Flat A. The top bar shows the whole budget; net worth is hidden because it cannot be split by property."; bars January PLN 2,000 / PLN 300, M PLN 0 / PLN 1,120, the rest PLN 0 / PLN 0; categories Renovation PLN 1,000 70%, Bills PLN 420 30% (no Food); heat map rows Renovation and Bills per month; the monthly chart spans the full row; KPI bar unchanged. Flat B: income PLN 0, expenses PLN 500, balance −PLN 500, "margin –" |
| PFLT-08 | P2 | E2E | "Garage" without lines next to Flat A with lines; filter Garage on the month view and the dashboard | Month: "No transactions for this property this month."; dashboard: "No transactions for this property in <year>." with income and expenses PLN 0 and no net-worth card |
| PFLT-09 | P1 | E2E | Flat A with Rent in M-2 and M, Flat B in M; archived "Old flat" with a line in M-1. Detail page of Flat A: "Show transactions"; back, Clear; matrix heading "Show transactions: <M-2>"; Old flat: "Show transactions" with the KPI month at M-1 | Month view of M filtered to Flat A (only its row); M-2 heading and the KPI month at M-2 with only "Old rent"; Old flat: "Old flat (archived)" chosen and its M-1 row |
| PFLT-10 | P2 | E2E | Polish: Mieszkanie (Czynsz najmu, split with Jedzenie), archived Stary lokal, Garaż without lines; month view, search hint, dashboard, detail links | "Nieruchomość", "Wszystkie nieruchomości", "Stary lokal (zarchiwizowana)"; "Wyczyść filtr nieruchomości"; notes "Tylko: Mieszkanie. Pasek u góry i panel boczny pokazują cały budżet." and "Tylko: Mieszkanie. Pasek u góry pokazuje cały budżet; majątek netto jest ukryty, bo nie dzieli się na nieruchomości."; "część z"; "Wpisz opis, kategorię, konto, nieruchomość lub kwotę, aby przeszukać wszystkie miesiące."; "marża", and "stopa oszczędności" unfiltered; "Brak transakcji tej nieruchomości w tym miesiącu." and "Brak transakcji tej nieruchomości w <rok>."; "Pokaż transakcje" and "Pokaż transakcje: <miesiąc rok>" |
| PFLT-11 | P3 | E2E | 960x640: a 60-character property name chosen; month view and dashboard | No horizontal page scroll; the month header, the kind chips, the select, the clear button and the note inside the viewport; on the dashboard the select, the clear button, the note and the three cards inside the viewport |
| PFLT-12 | P3 | M | Dark theme and keyboard: accent border of the chosen select, the clear button, the note, the "part of" line | Readable; the clear button reachable with Tab; screen reader announces the note |

### 5.26 Bill schedules (BBB-039, ADR-0008)

Source: `docs/backlog.md` BBB-039 ("From a property page: "expect this bill" with category, frequency (monthly, every 2 months, quarterly, yearly), due day, expected amount or 12-month average"), `docs/spec/features.md` "Bills (BBB-039)" under Asset detail and the categories rules under Settings, `docs/spec/data-model.md` "bill_schedules" and "Bill schedules (BBB-039)", log 2026-11-29 (BBB-039), ADR-0008. Out of scope: bill status, the bills board, the dashboard widget and the sidebar badge (BBB-040), the recurring link (BBB-041), trends (BBB-042). Tests live in `e2e/bill-schedules.spec.ts`. English UI unless the case says Polish; base currency PLN; account PKO; the Properties module on. Properties, categories, accounts, rates and transactions are created by calling the Tauri commands directly; schedules through the dialog unless the case says backend (`create_bill_schedule`, `update_bill_schedule`, `remove_bill_schedule`, `list_bill_schedules`, `bill_average`). "M" is the month of the run, "today" the day of the run. Table rows are read as category, rule line, amount and the line under the amount.

| ID | P | Method | Case | Expected |
|---|---|---|---|---|
| BILL-01 | P1 | E2E | Rental "Flat A" without schedules; open its page; "Expect this bill"; Esc; open again, "Cancel"; open again, click outside | Card "Bills" with "Bills you expect for this property, amounts in PLN." and "No expected bills yet. Add a bill that comes regularly, e.g. electricity every month.", no table; dialog "Expect this bill" with "Flat A" below the title, focus in "Category" (preselected Bills, the first category), "Grace days" 7 with its hint, "How often" with monthly / every 2 months / quarterly / yearly (monthly chosen), "Due day (day of month)" 10, "First period" = M, the dates hint, group "Expected amount" with "12-month average (no expenses in this period)" checked and "Fixed amount", no amount field, Cancel and Save; Esc, Cancel and the outside click close it and focus returns to "Expect this bill"; nothing stored |
| BILL-02 | P1 | E2E | "Electricity" on Flat A: 300 on the 1st of M, 200 on the 1st of M-11, a split (Electricity 150 Flat A, Electricity 70 Flat B, Food 30), 10,01 EUR at 4,30 in M-5 (43,04); not counted: 999 on the last day of M-12, 888 on the 1st of M+1, Electricity 400 on Flat B, 250 without a property, a transfer with an Electricity line on Flat A, a capital line and an income line on Flat A, Water 100 on Flat A. Dialog with Electricity, each frequency; save quarterly | Sum 693,04: radio "12-month average: ≈ PLN 58" (monthly, 69 304 / 12 = 5 775), "≈ PLN 116" (every 2 months, 11 551), "≈ PLN 173" (quarterly, 17 326), "≈ PLN 693" (yearly, 69 304); `bill_average` returns exactly these minor units; the hint names the 12 months M-11 – M; a category without lines shows the "no expenses" label; toast "Bill saved."; row Electricity, "quarterly, due day 10 · first period: <M>", "≈ PLN 173", "12-month average"; stored `expected_amount` null, `active_from` the 1st of M |
| BILL-03 | P1 | E2E | Data of BILL-02 with a monthly average schedule; KPI "Previous month"; reopen the dialog; "Next month" twice | M-1: row and radio "≈ PLN 116" (139 204 / 12: the line of M-12 counts, the line of M does not), hint M-12 – M-1; M+1: "≈ PLN 115" (138 104 / 12), hint M-10 – M+1 |
| BILL-04 | P1 | E2E | New bill Water, "Fixed amount" 540, every 2 months, due day 31, first period M+1, grace 0; then Bills with the average; restart and open the profile | "Fixed amount" reveals "Amount (PLN)"; saved; rows sorted by name: Bills ("monthly, due day 10 · first period: <M>", "≈ PLN 0", "12-month average"), Water ("every 2 months, due day 31 · first period: <M+1>", "PLN 540", no average line); stored 54 000, due day 31, grace 0, `active_from` `YYYY-MM-01`; the second dialog preselects Bills (the first category without a bill); after the restart the same rows |
| BILL-05 | P1 | E2E | Edit Electricity (quarterly average): change to every 2 months, due day 20, first period January 2026, grace 3, fixed 540.50; then back to the average | Dialog "Edit bill" with the stored values and the average checked; after save "every 2 months, due day 20 · first period: January 2026", "PLN 540.50"; stored values match, `active_to` stays null; back to the average: "≈ PLN 116" with "12-month average", stored amount null |
| BILL-06 | P1 | E2E | Electricity on Flat A; a second Electricity on Flat A through the dialog; Electricity on Flat B; Water on Flat A; edit Water to Electricity | "This property already has a bill in this category for this period. Edit it or start in a later month." in the dialog (role alert), the dialog stays, one Electricity row; Flat B and Water save; the edit to Electricity is refused the same way |
| BILL-07 | P1 | E2E | Water starting M+1; remove; Undo. Then Gas starting M with the due day = today's day; remove | No confirm; toast "Bill removed: Water." with Undo; the empty text is back; Undo: "Restored.", the row back with the same id; Gas (first due date today, not before today) is deleted at once the same way |
| BILL-08 | P1 | E2E | Gas starting M-1, due day 1 (first due date before today); remove and dismiss the confirm; remove and accept; backend remove again; new Gas from M, then from M+1; a schedule from M with the due day before today | Confirm "End the bill “Gas”? It will no longer be expected from tomorrow; earlier periods stay in the history."; dismissed: row stays, `active_to` null, no toast; accepted: toast "Bill ended: Gas, last day <today>." without Undo, the row disappears, stored `active_to` = today, still listed by `list_bill_schedules`; again: `ended` = the same day, no token; Gas from M refused (`bill_schedule_exists`, alert in the dialog), from M+1 saved and listed; the due day just before today counts as in use |
| BILL-09 | P1 | E2E | Flat A with a Water schedule archived; open its page; backend create and update on it | The Water row is listed; no "Expect this bill" button; `create_bill_schedule` refused with `asset_archived`; `update_bill_schedule` of the existing one works |
| BILL-10 | P1 | E2E | Categories: income Rent, capital Renovation, operating Water, Old fees (operating) with a backend schedule on Flat A, then archived; new bill and edit of Old fees | New: only active operating expense categories, sorted by name (Bills … Water), no Rent, Renovation, income or archived ones; edit of Old fees lists Old fees as well and saves |
| BILL-11 | P1 | E2E | Backend `create_bill_schedule` / `update_bill_schedule` / `remove_bill_schedule` with an unknown asset, a vehicle, an archived property, income, capital, archived and unknown categories, frequency `weekly`, due day 0 and 32, amount −1, grace −1 and 61, first period `2026-13`, a duplicate, an unknown id, another property on update; boundaries due day 1 and 31, grace 0 and 60, amount 0, kind other; UI due day 32, grace 61 | `not_found`, `bill_asset_invalid`, `asset_archived`, `bill_category_invalid` (four times), `invalid_frequency`, `invalid_due_day` (twice), `invalid_expected_amount`, `invalid_grace_days` (twice), `invalid_date`, `bill_schedule_exists`, `not_found` (update and remove of an unknown id), `bill_asset_mismatch` (update with another property, the schedule keeps its property); nothing stored by a refusal; the boundary inputs are accepted; the dialog does not save the out-of-range values and stays open |
| BILL-12 | P1 | E2E | Water and Electricity used only by schedules on Flat A (no lines): Settings; archive Water; merge Electricity into Housing | Both rows "0 lines · bill", no "Delete" button, "Archive" and "Merge into…" offered (an unused category keeps "0 lines"); backend `delete_category` refused with `category_in_use`; Water archived, its schedule stays; merge: Electricity archived, its schedule now in Housing (same id) on the property page and in `list_bill_schedules`, no error |
| BILL-13 | P2 | E2E | Polish: Mieszkanie with Rachunki lines (2 772 in the period); bill Rachunki, average; bill Prąd fixed 540 every 2 months due day 20 from January 2026; duplicate; remove a future one; end an old one | "Rachunki" card, "Rachunki, których spodziewasz się dla tej nieruchomości, kwoty w PLN.", "Nie ma jeszcze oczekiwanych rachunków. Dodaj rachunek, który przychodzi regularnie, np. prąd co miesiąc."; "Oczekuj tego rachunku"; fields "Kategoria", "Dni tolerancji", "Jak często" (co miesiąc, co 2 miesiące, co kwartał, co rok), "Termin (dzień miesiąca)", "Pierwszy okres", "Oczekiwana kwota", "Średnia z 12 miesięcy: ≈ 231 zł", "Stała kwota", "Kwota (PLN)", "Anuluj", "Zapisz"; rows "co miesiąc, do 10. · pierwszy okres: <M>" "≈ 231 zł" "średnia z 12 mies." and "co 2 miesiące, do 20. · pierwszy okres: Styczeń 2026" "540 zł"; columns "Rachunek", "Oczekiwana kwota"; "Zapisano rachunek.", "Ta nieruchomość ma już rachunek w tej kategorii w tym okresie. …", "Zmień rachunek", "Usunięto rachunek: …" with "Cofnij", "Zakończyć rachunek „…”? …", "Zakończono rachunek: …, ostatni dzień <dd.mm.rrrr>." |
| BILL-14 | P3 | E2E | 960x640, Polish: a 72-character property name, five schedules with long category names and amounts up to 9 999 999,99; the dialog | No horizontal page scroll; no overflow in the bills card and its cells; row buttons and "Oczekuj tego rachunku" inside the viewport after scrolling; in the dialog the title, every field, both radios, the amount field and Zapisz inside the viewport after scrolling, no horizontal overflow in the dialog |
| BILL-15 | P3 | M | Dark theme and keyboard: the bills card, the dialog, focus order, the radio group | Readable; Tab reaches every control in order; the radios move with the arrow keys |
| BILL-16 | P1 | E2E | Flat A: Gas from M-2 (in use, open) and Heating from M+1; Flat B: Gas from M+1. Settings: merge Gas into Heating; backend merge Heating into Gas; end Flat A's Gas today; merge again | Refused: error toast "Cannot merge: both categories have an expected bill for the same property in the same period. End or remove one of them on the property page and try again." (`merge_bill_conflict` both ways), Gas not archived, schedules unchanged; after ending Gas (`active_to` today, before Heating starts) the merge goes through: Gas archived, all three schedules in Heating (Flat A ended, Flat A open, Flat B) |

## 6. Exploratory sessions (60 min each)

1. "One month of the client": 5 properties and 2 cars, without modules; enter a realistic month of bills and rents; note friction.
2. "Owner's Excel habits": reproduce a month from `szablon_budzet_v3.xlsx` and compare totals with Excel.
3. "Keyboard only": a week of transactions without the mouse.
4. "Breaking it": odd inputs, fast clicking, month switching during saves, restore in the middle of work.

## 7. Suspected defects from the code review (to confirm)

Found by reading the code, then reproduced with E2E on 2026-11-28. Column "Result" gives the TST key or the state.

| ID | Area | Suspicion | How to reproduce | Case | Result |
|---|---|---|---|---|---|
| D-01 | Recurring | Confirming or skipping a later pending item silently drops all older pending items of the same rule (`last_generated` jumps forward). | Expense dated 3 months ago, monthly, not automatic. In Month click "Skip" (or "Add") on the newest item. | REC-04 | confirmed, TST-003 |
| D-02 | Recurring | Deleting a category referenced only by a recurring template breaks the whole recurring list, the pending box and automatic generation, silently. `delete_category` does not check templates. | Expense with Repeat monthly in new category X; edit the transaction to category Y; delete X in Settings; open Settings > Recurring and Month. | CAT-09 | confirmed, TST-004 |
| D-03 | Transactions | Saving an edit recomputes `rate_to_base` from today's rate table, so editing only the description of an old EUR transaction can change its historical base value (conflicts with ADR-0003 intent). | EUR expense on day D with rate 4,30; add a manual rate 5,00 for day D; edit the description; check KPI for that month. | DAT-05 | confirmed, TST-005 |
| D-04 | Categories | Settings counts usage only from transactions, so a category with budget plans shows a delete button that then fails with "category in use". | Plan 100 for a new category, no transactions, delete it. | CAT-06 | confirmed, TST-006 |
| D-05 | Accounts | Duplicate account name hits the `UNIQUE` constraint and the UI shows the raw SQLite message inside "error.generic". | Create two accounts named "PKO". | ACC-03 | confirmed, TST-007 |
| D-06 | Backups | A `-before-restore` file made today counts as today's daily backup, so no regular daily backup is made that day. | Restore something, restart. | BAK-01 | still true in 0.0.3; accepted as designed together with "a manual backup counts as the day's backup" (log 2026-11-28) |
| D-07 | Settings | Load errors of recurring rules and backups are not caught; the lists just stay empty with no message. | Follows from D-02. | CAT-09 | confirmed, part of TST-004 |
| D-08 | Budget | "Copy from previous month" has no overwrite confirmation and wipes the plan when the previous month is empty. | Plan Food 500, previous month empty, click copy. | BUD-03 | confirmed, TST-008 |

## 8. Open questions for the owner

| ID | Question |
|---|---|
| Q-01 | Undo after delete is an acceptance criterion of the Month view but planned only for BBB-026. Test as "not in v0.0.2"? Resolved: delivered in 0.0.3 (BBB-026). |
| Q-02 | Global search (all months) and "account without transactions can be deleted" are planned for BBB-025 and BBB-028. Same as above? Resolved: delivered in 0.0.3. |
| Q-03 | Should an archived account with a non-zero balance still count into net worth? Today it does. |
| Q-04 | Should transactions dated before an account's opening date be allowed? |
| Q-05 | When a generated recurring transaction is edited (e.g. new rent amount), should the rule change for the future? Today only the original template is used. |
| Q-06 | Should a rule stop generating when its account or category is archived? |
| Q-07 | Uninstall: keep or remove the data folder and backups? |

## 9. Test runs

### 2026-11-28, v0.0.2, Windows 11, debug build

- `cargo test` 8 passed; `npm run check` 0 errors.
- E2E: 33 tests, 27 passed, 6 failed. All 6 failures are confirmed bugs TST-003 to TST-008 (tests are left failing on purpose as regression tests).
- Phases: phase 0 confirmed Done; phase 1 moved back to In test (BBB-010, BBB-011, BBB-012, BBB-014 have bugs); phase 2: BBB-017, BBB-018, BBB-022 Done; BBB-016 has bugs; BBB-019 and BBB-020 wait for the manual checks below; BBB-021 needs the first push (BBB-023).
- Manual checks by the owner: BAK-07 "Open folder" passed; EXP-07 PL export in Polish Excel passed (feedback: the success message is easy to miss, BBB-071); GEN-06 theme "system" passed; INS-01/INS-02 installer and upgrade skipped by the owner. New bug from the owner: quick-add dialog needs scrolling (TST-009). BBB-019 and BBB-020 moved to Done.

### 2026-11-28, retest of TST-003 to TST-009 and BBB-071 (commit 9ec9897)

- `cargo test` 25 passed; `npm run check` 0 errors; fresh `npm run build:e2e`.
- E2E full suite in batches (one spec per command, low memory): smoke 6, transactions 16, recurring 6, data 10, layout 2, toasts 2: 42/42 passed.
- Upgrade check: a copy of the owner's real 0.0.2 database (in a temp `BBB_DATA_DIR`, original untouched) migrated to `user_version` 2 with `recurring_occurrences`; all transactions kept; Month, Settings, Budget, Dashboard open without errors.
- Result: TST-003 to TST-009, BBB-071 and BBB-030 Done; phase 1 back to Done; BBB-016 Done. Phase 2 stays In test only because of BBB-021 (needs the first push, BBB-023, owner).
- Gaps for the next round: no E2E for toasts while a dialog is open; TST-009 checked with `setViewportSize`, the owner should confirm on the real window.

### 2026-11-28, retest of phase 3 and TST-010 (v0.0.3, commit 78ee4e2)

- `cargo test` 58 passed; `npm run check` 0 errors; fresh `npm run build:e2e`.
- E2E in batches, one spec per command: smoke 6, layout 3, toasts 4, transactions 19, recurring 6, data 13, profiles 20, onboarding 15, search 3, undo 7: 96/96 passed; the real-data guard (GEN-17) stayed green.
- Upgrade check: a copy of the owner's real 0.0.2 data (`budget.db` with a 1 MB WAL and one backup) in a temp `BBB_DATA_DIR` became one profile "Mój budżet"; `user_version` 2; 2 accounts, 5 transactions and the settings kept; the backup moved to `backups/<profile-id>`; root `budget.db` gone.
- Code review: `profiles.rs`, `maintenance.rs`, `commands.rs` (undo, search, account delete, onboarding), Month view. New bugs TST-011 to TST-015.
- Result: TST-010, BBB-024, BBB-025, BBB-028, BBB-068, BBB-069 Done. BBB-026 (TST-013, TST-014) and BBB-029 (TST-011, TST-012) stay In test. BBB-027 waits for the owner's installer check on a 0.0.3 bundle. BBB-023 waits for the owner's push and tag.
- Plan rows updated for the new flows: GEN-02, PRF-01, PRF-03 (onboarding wizard), BAK-01, EXP-01 (per-profile folders).

### 2026-11-28, retest of TST-011 to TST-015 and BBB-072 (v0.0.3, commit b45002a)

- `cargo test` 67 passed; fresh `npm run build:e2e`.
- E2E in batches, one spec per command: data 15, undo 9, search 6, smoke 6, layout 3, toasts 4, transactions 19, recurring 6, profiles 20, onboarding 15: 103/103 passed; GEN-17 green.
- Code review of the fixes in `maintenance.rs` (per-profile subfolder in a custom folder, fallback with a warning toast) and `commands.rs` (undo kept on `undo_blocked` with a retry button, case-insensitive name check, `not_found` for missing rows). README install part read through.
- Result: TST-011 to TST-015, BBB-026, BBB-029, BBB-072 Done. New minor bug TST-016 (reported by the developer). Phase 3 stays In test for the owner: BBB-027 needs a 0.0.3 release bundle (the build was killed for low memory) and the installer check; BBB-023 needs the push and tag.

## 10. Owner checks at the end of the iteration

Collected for the owner's own test after phases 0-3 (report at the end of the iteration):

- TST-009: the quick-add dialog fits the real window without scrolling (E2E only checks emulated sizes).
- TST-010: the app window is fully visible above the taskbar on first start.
- BBB-027: install the 0.0.3 `-setup.exe` over 0.0.2: installer and uninstaller screens in Polish (English selectable); the existing data opens as the first profile; version 0.0.3 under the logo.
- BBB-068/069/024: create a second profile, go through the onboarding wizard, export it to `.bbb`, import it back, delete the copy (typing its name).
- BBB-023: the first push and the `v0.0.3` tag (owner only, steps in `docs/release/v0.0.3.md`).

## 11. Reporting

- Each run: date, version, environment, passed / failed / blocked per area; failed cases link to `TST` keys.
- Playwright HTML report and traces kept locally in `e2e/report/` (not committed).
