# Functional specification v1

- **Last change:** 2026-11-29 (TST-029)
- **Status:** Draft

v1 covers all features agreed on 2026-11-27 except password and encryption (ADR-0004) and spender tracking (ADR-0005). ADR-0006 to ADR-0018 are accepted. The product name is "Bad Boy Budget" (ADR-0017). Liabilities in v1 are borrowed loans and leasing (ADR-0015).

## Modules

Advanced features are grouped into modules, switched on in Settings. All are off by default (ADR-0014). The core is always on.

| Module | Views and fields it adds |
|---|---|
| Properties | Assets panel, Asset detail, Bills control, asset field on transactions |
| Vehicles | Vehicle page, fuel fields, reminders on the Dashboard, vehicle comparison |
| Loans and leasing | Loans view, `loan` accounts, leasing contracts on vehicles |
| Goals | Goals view, goal contributions in the budget, goal progress on the Dashboard |

## General principles

- **Simple by default, powerful on demand** (ADR-0014). Advanced features (assets, splits, goals, bill schedules) stay hidden until turned on or first used. Every view has an empty state that explains what it is for and offers one clear first action.
- **Two languages** (ADR-0012). Polish by default, English via a switch in Settings. Every string exists in `pl` and `en`; formatting follows the selected locale. User data is not translated.
- **Platforms** (ADR-0013). Windows and macOS installers; keyboard shortcuts use Ctrl on Windows and Cmd on macOS.

## Persistent UI elements

### KPI bar (always visible)

Shown on every screen, for the selected month. Values:

- net worth, with the month-over-month change on its own small line under the value (TST-030),
- income,
- expenses,
- monthly result (income - operating expenses, ADR-0009),
- left in budget (planned expenses - expenses, with the planned amount),
- savings rate (cash flow / income), shown automatically, no goals needed.

Layout (TST-020, TST-030): each value is a column with its name on top; the net-worth change is a third, small line under the net-worth value (green when >= 0, red when < 0), so it no longer widens the net-worth column. The month switcher on the left, the values on one row filling the rest of the width, right-aligned. When long values do not fit, the bar first narrows the gaps between the values (26 px down to 12 px), then shrinks the value text (down to 70 %); only when that is still not enough do the values wrap into a second row. It refits when the window width, the values, the language or the base currency change, and once the app font has loaded.

A capital outlay flagged "increases property value" (BBB-037) is still a cash expense: it stays in expenses, cash flow and the savings rate. Net worth goes down by the payment and up by the same value increase, so the month-over-month net-worth change shows it as neutral (apart from currency differences).

Acceptance criteria:

- [ ] Values update immediately after a transaction is added, edited or deleted.
- [ ] The month switcher in the bar changes the context of the whole app.
- [ ] An over-budget state is marked with colour and text, not colour alone.

### Profiles (ADR-0019, BBB-068, BBB-069)

- **First start** (no profiles yet): the welcome screen ("Krok 1 z 4" / "Step 1 of 4") asks for the language (Polski / English), a profile name (prefilled "Mój budżet" / "My budget" in the chosen language until edited) and an avatar (default Odi on sage). "Zaczynamy" / "Let's go" creates the profile (categories in that language), opens it and starts the onboarding wizard at step 2.
- **Onboarding wizard (BBB-024)** runs once for every newly created profile (first start and "Add profile"), never for imported or migrated profiles. One centred card with a step indicator ("Krok N z 4" / "Step N of 4"), the step title as heading, a body that scrolls inside the card when needed (fits 960x640), and a footer with "Wstecz" / "Back" (from step 3), "Pomiń na razie" / "Skip for now" (from step 3) and "Dalej" / "Next" (or "Zakończ" / "Finish" on the last step). Enter submits the step.
  1. **Profile and language:** the welcome screen or the Add profile dialog (both show "Step 1 of 4").
  2. **Base currency** ("Waluta bazowa" / "Base currency"): radio list of the seeded currencies (PLN, EUR, USD, GBP, CHF), PLN selected by default, with a short explanation that totals are shown in it and that automatic NBP rates work only with PLN. Next saves the choice (`set_base_currency`: sets `currencies.is_base`, clears exchange rates, turns the NBP auto-fetch off for a non-PLN base; refused with `base_currency_locked` "The base currency cannot be changed once transactions exist." when the profile has transactions). Account drafts that still use the old base currency follow the new one.
  3. **Accounts** ("Twoje konta" / "Your accounts"): suggestion chips "Konto osobiste" / "Personal account" (current), "Gotówka" / "Cash" (cash), "Oszczędności" / "Savings" (savings) fill the first empty account row (or add a row) with that name and type and move the focus to its opening balance. Each row is a group "Konto N" / "Account N" with Name, Type (current, savings, cash, investments), Currency (default base), Opening balance (amount mask) and Opening date (default today), plus a remove button when there is more than one row; "Dodaj kolejne konto" / "Add another account" adds a row. Completely empty rows are ignored. Next needs at least one account ("Dodaj co najmniej jedno konto." / "Add at least one account."), a name on every filled row ("Enter a name.") and unique names ("An account with this name already exists."). Accounts are saved only at the end.
  4. **Categories** ("Kategorie" / "Categories"): the default expense and income categories as chips with a remove button ("Usuń kategorię X" / "Remove category X"; deletes the category at once, only unused ones can be deleted) and an input "Nowa kategoria" / "New category" with an Expense/Income switch and "Dodaj" / "Add" (Enter adds).
  - **Finish** creates all accounts in one transaction, marks the profile done (`onboarding_done = 1`) and opens the Dashboard. **Skip for now** marks the profile done as well: on step 3 it creates no accounts and opens Accounts with no dialog open, where the empty state and the "Nowe konto" / "New account" button offer adding the first account (TST-024); on step 4 it saves the accounts from step 3 and opens Accounts.
  - The wizard is shown while the profile's setting `onboarding_done` is `0` (written by profile creation) and the profile has no accounts. Profiles without the setting (created before BBB-024, imported or migrated) or with any account never see it. Closing the app mid-wizard shows the wizard again from step 2 when the profile is opened.
- **Profile picker** on start when "Show profile picker on start" is on (default) or no last profile is known: title "Kto dziś budżetuje?" / "Who is budgeting today?", a tile per profile (120 px avatar and name, keyboard-focusable buttons) and an "Add profile" tile. The picker is in the language of the last opened profile (Polish if unknown). Choosing a tile opens that profile on the Dashboard.
- **Add profile** dialog ("Step 1 of 4"): name, avatar, language; "Create profile" creates and opens it in the onboarding wizard at step 2. Esc or Cancel closes it. Empty name: "Enter a name."
- **Avatars:** Odi in six badge colours (sage, blue, plum, terracotta, graphite, mustard) or initials (first letters of up to two words of the name).
- With the picker off and a last profile known, the app opens that profile directly.
- **Switching** from the sidebar ("Switch profile") returns to the picker. Opening a profile closes the quick-add dialog, clears toasts, resets the month to the current one and reloads all screens; due automatic recurring transactions and the optional NBP fetch run for the opened profile, and its daily backup is made when it is opened.
- **Settings > General:** "Show profile picker on start" toggle (app-wide) and "Current profile": rename and change the avatar.
- **Own photo (BBB-073):** every avatar choice (welcome screen, Add profile, Import profile, Settings > Current profile) has "Wybierz zdjęcie…" / "Choose photo…" (hint "PNG, JPEG lub WebP, do 5 MB" / "PNG, JPEG or WebP, up to 5 MB"). The file is checked in the app first: another type gives "Wybierz obraz PNG, JPEG lub WebP." / "Choose a PNG, JPEG or WebP image.", over 5 MB "Obraz jest większy niż 5 MB. Wybierz mniejszy." / "The image is larger than 5 MB. Choose a smaller one.", a file that cannot be decoded "Nie można odczytać tego obrazu. Wybierz inny plik." / "This image cannot be read. Choose another file.". A valid image opens "Przytnij zdjęcie" / "Crop the photo": the image in a 240 px circle (it always fills the circle), dragged with the mouse or moved with the arrow keys while the circle (a button "Położenie zdjęcia" / "Photo position") has focus, zoomed with the "Powiększenie" / "Zoom" slider (1x to 4x) or the + and - keys; "Użyj zdjęcia" / "Use photo" or "Anuluj" / "Cancel" (also Esc, which closes only the crop dialog). The crop is drawn in the app into a 256x256 JPEG (quality 0.88, white background), shown as an extra "Własne zdjęcie" / "Own photo" choice after the Odi avatars and initials and selected. With a photo the button reads "Zmień zdjęcie…" / "Change photo…" and "Usuń zdjęcie" / "Remove photo" appears; removing it selects Odi on sage if the photo was selected. The photo is saved with the form (Let's go, Create profile, Import, Save) only when it is the selected avatar: while the form is open, choosing an Odi avatar or initials keeps the photo as a choice, but saving with another avatar deletes the stored photo (no hidden photo stays in the profile or its export). The photo appears round on the picker tile, in the sidebar and in the avatar choices. Rust refuses data that is not PNG, JPEG or WebP ("Zdjęcie musi być obrazem PNG, JPEG lub WebP." / "The photo must be a PNG, JPEG or WebP image.") or over 512 KB ("Zdjęcie jest za duże." / "The photo is too large."). The photo is stored in the profile database, so export, import, backups and restore carry it; importing a `.bbb` with a photo prefills it (and selects it when the exported profile used it).
- Each profile has its own data, settings (language, theme, modules), backups and exports.
- **Tile menu** on the picker: each profile tile has an options button ("Opcje profilu: <name>" / "Profile options: <name>") with "Eksportuj profil" / "Export profile" and "Usuń profil" / "Delete profile". Esc or a click outside closes the menu. Settings > General > Current profile has the same two buttons next to Save.
- **Export profile:** a save dialog opens in the profile's export folder (`Bad Boy Budget/export/<profile id>/`) with the file name `<profile name>.bbb`; the app writes a consistent copy of the profile database (also while it is open) and shows "Profile exported to <path>" / "Wyeksportowano profil do <path>". Cancelling the dialog does nothing.
- **Import profile** ("Importuj profil" / "Import profile" below the tiles on the picker and below "Let's go" on the first-start screen): an open dialog for `*.bbb` files. A file that is not a Bad Boy Budget profile is refused with "This file is not a Bad Boy Budget profile." / "Ten plik nie jest profilem Bad Boy Budget."; a file from a newer app version with "This profile comes from a newer version of the app. Update the app first." / "Ten profil pochodzi z nowszej wersji aplikacji. Najpierw zaktualizuj aplikację.". A valid file opens the "Import profile" dialog with the name (from the export, else the file name) and avatar prefilled and editable; "Import" adds it as a new profile (the picker shows the new tile, toast "Profile "<name>" imported"); empty name: "Enter a name." Older files are upgraded to the current schema. The same file can be imported more than once (each time a new profile).
- **Delete profile:** a confirmation dialog explains that the profile and all its data are removed and a last backup is kept in the backups folder; "Delete" stays disabled until the exact profile name is typed (case-sensitive). Deleting writes `backup-<timestamp>-before-delete.db` into the profile's backups folder, removes the profile's database folder and its tile, and shows "Profile "<name>" deleted. Last backup: <path>". Deleting the open profile closes it and returns to the picker; deleting the last profile shows the first-start screen.
- **Switching** closes the open profile's database before the picker is shown.

### Sidebar navigation

Under the logo: the active profile (avatar and name) with a "Switch profile" link-style button.

Items:

- always: Dashboard, Month, Budget, Accounts, Import, Settings, and an "Add" button (shortcut `N`);
- with the matching module on: Properties ("Nieruchomości" / "Properties", between Accounts and Import, BBB-032), Bills ("Rachunki" / "Bills", right after Properties, BBB-040; only while at least one bill schedule exists), Vehicles, Loans, Goals.
- Bills badge (BBB-040): a round badge with the number of bills that are missing or have an unusual amount in the month selected at the top (all properties, the property filter does not apply). Screen readers get it in the link name: "Rachunki (do sprawdzenia: 3)" / "Bills (3 need attention)", for 1 "Bills (1 needs attention)". No badge at 0. It follows the selected month and every data change.

Bottom area: Settings (both settings parts, BBB-081) with a help button ("?" icon, accessible name "Pomoc" / "Help") to its right.

### In-app help (BBB-065)

- Opens only on demand from the "?" button in the sidebar, never by itself. A modal dialog "Pomoc" / "Help" (fits 960x640, body scrolls) closed with the close button, Esc or a click on the scrim; the `N` shortcut is off while it is open. Focus goes to the active tab when it opens and back to the "?" button when it closes.
- Two tabs (Left/Right arrows switch them): "Co nowego" / "What's new" (selected on open) and "Przewodnik" / "Tour".
- **What's new** shows the entry of the current app version (version from `package.json`): the version header, the sub-headings (e.g. "Nowe funkcje:" / "New features:") and the bullet lists with nested bullets. Source: `docs/version-history.txt` (Polish) and `docs/version-history-en.txt` (English, same structure), bundled at build time; the entry is found by the header line that contains the version number and is underlined with dashes. If there is no entry: "Brak opisu zmian dla wersji X." / "No release notes for version X.".
- **Tour:** 6 steps (quick add, month view, budget, dashboard, accounts and rates, settings and backups), 12 when the Properties module is on (BBB-080: after accounts and rates come "Nieruchomości" / "Properties", "Strona nieruchomości" / "Property page", "Wyceny" / "Valuations", "Wydatki na nieruchomość" / "Property expenses", "Oczekiwane rachunki" / "Expected bills" and "Kontrola rachunków" / "Bills control"; settings stays last; the drawings show the Properties and Bills sidebar items only then), each with a title, one or two sentences and a small schematic drawing of the screen (inline SVG in the theme colours, works in dark mode). "Wstecz" / "Back" (disabled on the first step), "Dalej" / "Next" (on the last step "Zamknij" / "Close"), indicator "2 / 6" (or "2 / 12" with the module on). The tour starts at step 1 every time the dialog opens.
- **Dot on the "?" button** (described to screen readers as "Nowości w tej wersji" / "New in this version") while the profile setting `help_seen_version` differs from the current version, i.e. after an update. Showing the What's new tab sets it to the current version. A newly created profile (first start or "Add profile") gets the current version at creation, so it has no dot; an existing profile without the setting (from 0.0.3 or earlier, imported or migrated) shows the dot.

### Notifications (toasts)

- One shared toast stack in the bottom-right corner, above everything, newest on top, at most 3 at a time. While a modal dialog is open (quick-add, account editor, confirmation dialog) the stack moves into the dialog's scrim, top-right above the dialog; the dialog shrinks (its body scrolls) to make room, so toasts never cover its controls (Save, Save and add another, Delete, close) at any window size down to 960x640.
- Success (backup made, backup restored, CSV exported with the file path, NBP rates fetched with their date, settings saved, plan copied, account saved) and info ("Previous month has no plan") toasts disappear after about 4 seconds; errors from these actions stay until closed with the close button.
- A toast can carry one action button (used by undo, BBB-026). Inline validation errors inside dialogs stay where they are.
- Undo after delete (BBB-026): deleting a transaction, an account or a category (after the existing confirmation, where there is one) shows a success toast "Transaction deleted." / "Account {name} deleted." / "Category {name} deleted." with an "Undo" ("Cofnij") button for about 8 seconds. Undo puts the deleted rows back with their original ids (a transaction with its split lines, tags and recurring-occurrence link; an account with its valuations; a category), refreshes the screens and shows "Restored." ("Przywrócono."). The app remembers the last 10 deletions of the open profile, in memory only: switching, closing or deleting the profile, restoring a backup or restarting the app forgets them. If the rows can no longer be put back (unknown or forgotten token, another profile, an id taken in the meantime, an account name now used by another account in any letter case) an error toast "This can no longer be undone." stays until closed and the deletion is forgotten. If the restore is blocked because a row it refers to is still deleted (a transaction whose category or account was deleted after it), the deletion is kept (TST-013, error `undo_blocked`): an error toast "Restore the deleted category or account first, then try again." / "Najpierw przywróć usuniętą kategorię lub konto, potem spróbuj ponownie." stays until closed and carries its own "Undo" / "Cofnij" button, so after undoing the category or account delete the transaction can still be restored. Deleting a row that no longer exists shows "Not found." and offers no Undo. A kept deletion still counts towards the last 10 and is forgotten on profile switch, close, delete, backup restore or restart.

### Confirmation dialog (TST-026)

- Every "asks first" / "after confirmation" in this spec is the app's own confirmation dialog, never the browser's native `confirm()` box. It is a modal `alertdialog` in the app's style (theme tokens, dark mode, fits 960x640) above every other dialog (Quick add, property, valuation, bill, Help), with a title (its accessible name), the message (its description) and two buttons: "Anuluj" / "Cancel" and a confirm button named after the action ("Usuń" / "Delete", "Archiwizuj" / "Archive", "Nadpisz" / "Overwrite", "Cofnij" / "Undo", "Zakończ" / "End", "Przywróć" / "Restore", "Scal" / "Merge"). The confirm button is red text (danger) when the action deletes or replaces data (delete, overwrite a plan, undo a sale, restore a backup, merge), otherwise the primary green button.
- Keyboard: focus goes to the confirm button when the dialog opens (as with the native box, so Enter confirms); Tab and Shift+Tab move between the two buttons only; Enter confirms (or cancels when Cancel has focus); Esc cancels. Clicking the scrim cancels. While it is open no key reaches the page or the dialog under it: Esc closes only this dialog (Quick add or the property dialogs under it stay open) and the `N` shortcut does nothing. When it closes, focus returns to the element that opened it (when that element still exists).
- Toasts shown while it is open appear in its scrim above the dialog (see Notifications); only the topmost open dialog shows the toast stack.
- Uses: Quick add Delete ("Usunąć transakcję?" / "Delete the transaction?"), account archive with a balance and account delete (Accounts and rates), budget copy and set from averages ("Nadpisać plan?" / "Overwrite the plan?"), undo of a property sale or hand-over, ending a bill, backup restore, category merge and recurring transaction delete (Settings).

## Views

### Dashboard (analytics)

- KPIs for the selected period (year or last 12 months): net worth, income, expenses, average savings rate.
- Charts:
  - monthly income and expenses,
  - net worth over time, with the change decomposition (ADR-0010),
  - expenses by category,
  - category x month heat map,
  - goal progress (only when goals exist),
  - year-over-year comparison.

Acceptance criteria:

- [ ] Period selection: year, last 12 months, custom range.
- [ ] Clicking a chart element (category, month) opens the filtered transaction list.
- [ ] Monthly average computed over months with data (as in Excel), switchable to all months.

### Month (transactions)

- Month transactions grouped by day: kind, description, category, asset (only when the Properties or Vehicles module is on), account, amount, base amount. BBB-034: with the Properties module on, the line under the description reads "<category> · <property>" (for a split, "N pozycje" / "N lines" followed by the distinct property names of its lines, comma separated); nothing is added for lines without a property or with the module off.
- Filters: kind, category, asset, account, tag. Full-text search on description. Built so far: kind chips and the property filter (BBB-038, see Property filter below).
- BBB-038: with the Properties module on, both search scopes also match the property names of the lines, and the All months hint reads "Wpisz opis, kategorię, konto, nieruchomość lub kwotę, aby przeszukać wszystkie miesiące." / "Type a description, category, account, property or amount to search all months."
- Search scope switch next to the search field: "This month" (default, filters the month's list) or "All months" (BBB-025). All months searches every transaction by description, category name of any line, account names (from and to) and amount (the typed text also as a number: "186,40", "186.4" and "186" all find 186.40), case-insensitive including Polish letters, newest first, at most 200 results (a note "Showing the newest 200 results" when the limit is reached). Results are grouped by month (heading with the month name) and day; kind filters apply; clicking a row opens the edit dialog. An empty query in All months shows a hint instead of results.
- Side panel:
  - category budget (plan / real / left),
  - goal contributions (only when goals exist),
  - account balances (opening -> closing).

Acceptance criteria:

- [ ] In-place or dialog editing; delete with confirmation and undo.
- [x] Search also works globally (all months) (BBB-025).

### Property filter (BBB-038)

With the Properties module on and at least one property (kind real estate or other, sold and handed-over ones included), the month view and the dashboard show a select "Nieruchomość" / "Property": "Wszystkie nieruchomości" / "All properties" (default), then the active properties by name, then the sold and handed-over ones (BBB-074) as "<name> (sprzedana)" / "<name> (sold)" or "<name> (przekazana)" / "<name> (handed over)". With the module off, or with no property, the select is hidden and nothing is filtered.

- **One filter for both screens:** the choice is shared between the month view and the dashboard (one app-level value), kept in memory only: it survives moving between screens and months, and is cleared by switching or reopening a profile and by restarting the app. Turning the module off ignores it; turning the module on again in the same session brings the chosen property back.
- **While filtered:** the select gets an accent border, a round button "Wyczyść filtr nieruchomości" / "Clear property filter" (an x icon) appears next to it, and a note under it says what is not filtered (read out by screen readers when it changes):
  - month view: "Tylko: <name>. Pasek u góry i panel boczny pokazują cały budżet." / "Only <name>. The top bar and the side panel show the whole budget.";
  - dashboard: "Tylko: <name>. Pasek u góry pokazuje cały budżet; majątek netto jest ukryty, bo nie dzieli się na nieruchomości." / "Only <name>. The top bar shows the whole budget; net worth is hidden because it cannot be split by property."
  Clearing moves the focus back to the select.
- **Which transactions:** those with at least one income or expense line on the property. Transfers never have a property, so they never appear (the "Transfery" / "Transfers" chip shows 0). The sale transaction of a sold property (BBB-074) has no lines, so it is not listed under the property filter either.
- **Split transactions:** only the lines on the property count. The row amount is the sum of those lines, with "część z <total>" / "part of <total>" under it when the transaction has other lines; the category line still lists "N pozycje · <properties>"; the day total sums the property's lines only (base currency, stored rate). A transaction whose lines are all on the property looks as usual.
- **Month view:** the list, the kind chips and their counts, the day totals and both search scopes (This month / All months) follow the filter; kind filters and search combine with it. The KPI bar and the side panel (budget, account balances) stay unfiltered. An empty month says "Brak transakcji tej nieruchomości w tym miesiącu." / "No transactions for this property this month."
- **Dashboard:** income, expenses (with capital outlays), the year's balance and, under it, the margin "marża <rate>" / "margin <rate>" (result / income of the property; it replaces "stopa oszczędności <rate>" / "savings rate <rate>" while filtered), the monthly bars, expenses by category and the heat map use only the property's lines. The net-worth card and the net-worth chart are hidden while filtered (net worth cannot be split by property; the KPI bar still shows it); the monthly chart then takes the full width. With no lines in the year: "Brak transakcji tej nieruchomości w <year>." / "No transactions for this property in <year>."
- **From the property detail page:** the button "Pokaż transakcje" / "Show transactions" in the header opens the month view for the month selected at the top, filtered to the property; every month heading of the matrix is a link "Pokaż transakcje: <month>" / "Show transactions: <month>" that does the same for that month.

### Quick-add dialog

- Switch: Expense / Income / Transfer.
- Default fields: amount, category (recent first), account, date (default today), description. Tags are optional.
- Asset field: shown only when the Properties or Vehicles module is on and at least one asset exists. Prefilled from the last transaction with the same description; if only one vehicle exists, fuel defaults to it.
- **Property field (BBB-034):** with the Properties module on and at least one active property (kind real estate or other, not archived), expense and income transactions show an optional select "Nieruchomość" / "Property" below the category, with the empty option "Bez nieruchomości" / "No property" (default) and the active properties sorted by name. In split mode every line gets its own select between its category and its amount ("Nieruchomość pozycji N" / "Line N property"); the first line takes the property of the single line, new lines start with no property, and leaving split mode keeps the first line's property. Transfers have no property.
  - **Suggestion:** picking a description suggestion fills in the property of the first line of the last transaction with that description (the same rule as the category), but only while the user has not changed the property field in this dialog, and only with an active property (an archived or unknown one leaves "No property"). It never overwrites a choice the user made, nor the property an edited transaction already has. "Save and add another" resets the field and the rule.
  - **Sold and handed-over properties (BBB-074, formerly archived):** they are not offered for new choices. When an edited transaction already points to such a property, the select also lists it as "<name> (sprzedana)" / "<name> (sold)" or "<name> (przekazana)" / "<name> (handed over)" and keeps it; the field is shown for such a transaction even when no active property is left.
  - **Module off:** the field is hidden, nothing is suggested, and editing a transaction keeps the properties its lines already have (no data is lost).
  - Errors: `unknown_asset` ("Nie znaleziono tej nieruchomości." / "This property was not found.") and `asset_archived` ("Ta nieruchomość została sprzedana lub przekazana. Wybierz inną albo cofnij sprzedaż lub przekazanie w Nieruchomościach." / "This property was sold or handed over. Choose another one, or undo the sale or hand-over in Properties.").
- **Increases property value (BBB-037):** on an expense whose category has the class "Nakład inwestycyjny" / "Capital outlay" and whose property is a rental property, a checkbox "Zwiększa wartość nieruchomości" / "Increases property value" appears under the property select, unchecked by default, with the hint "Kwota doliczy się do wyceny od dnia transakcji." / "The amount is added to the valuation from the transaction date." (the hint is its description, not part of its name). In split mode every such line gets its own checkbox under its row, named "Pozycja N zwiększa wartość nieruchomości" / "Line N increases property value". Hidden for income, transfers, operating categories, lines without a property and own-use homes (ADR-0008: no capex effect for own use). Choosing another category or property that does not qualify clears the tick; entering split mode moves it to line 1 and leaving split mode keeps line 1's tick. Editing loads it. With the Properties module off the checkbox is hidden and an edited transaction keeps its flags. Errors: `value_increase_not_allowed` ("Wartość nieruchomości może zwiększyć tylko nakład inwestycyjny przypisany do nieruchomości na wynajem." / "Only a capital outlay assigned to a rental property can increase its value.") and `missing_asset_rate` ("Brak kursu waluty nieruchomości z dnia transakcji. Dodaj go w Kontach i kursach." / "The property's currency has no exchange rate for the transaction date. Add one under Accounts & rates.") when the property's currency differs from the account's and has no exchange rate. Recurring copies keep the flag. The effect on the value is described under Properties.
- Transfer: source and target account. With different currencies, a second amount or a rate.
- A small "Split" link (ADR-0007) adds lines with their own amount, category and asset. Most transactions never use it.
- **Leaving split mode (TST-027):** every line has an enabled remove button "Usuń pozycję N" / "Remove line N", also when only two lines are left. Removing a line with three or more lines moves focus to the category of the line now in its place (or the last line). Removing one of the last two lines, or the link "Jedna kategoria" / "Single category" next to the category heading, leaves split mode: the remaining line (with the link: line 1) gives the single category, its property and its "Increases property value" tick (BBB-034, BBB-037); the amount stays the transaction total, whatever the line amounts were; focus moves to the amount field, so Enter and Ctrl+Enter save right away. The same works when editing a saved split transaction: saving it stores one line with the total. Enter / Ctrl+Enter rules are unchanged.
- Keyboard: `N` opens it (not while it, Help or a confirmation dialog is open, nor while typing in a field); Enter saves, Ctrl+Enter saves and adds another; both work wherever focus is while Quick add is open (TST-028), also on a clicked category chip or the "Więcej kategorii" / "More categories" list; plain Enter is left to buttons, lists (select) and multi-line fields, except that Enter on the already chosen category chip saves (Enter on an unchosen chip chooses it); Esc closes it wherever focus is, including after a suggestion was picked or a save failed (TST-022). Picking a suggestion moves focus to the description field; after a failed save focus returns to the Save button (or the amount field). Delete (when editing) asks first in a confirmation dialog "Usunąć transakcję?" / "Delete the transaction?" with the message "Na pewno usunąć? Przez kilka sekund będzie można to cofnąć." / "Delete for sure? You can undo it for a few seconds." and the button "Usuń" / "Delete"; Esc there closes only the confirmation, Quick add stays open (TST-026).
- Fits the window without scrolling at the default size (1360x880); at the minimum size (960x640) the header and the Save buttons stay visible and only the middle part scrolls when needed (TST-009).

Acceptance criteria:

- [ ] A transaction can be added with the keyboard only (Tab/Enter). "Save and add another" button.
- [ ] Description suggestions from history. Picking a suggestion fills in category, asset and account.
- [ ] Validation: amount > 0, account required, different accounts for a transfer, lines sum to the total.

### Budget

- Monthly plan per income and expense category. Planned goal contributions appear only when goals exist; there are no mandatory savings or investment rows.
- Shown: real, left, % used, "left to allocate" (planned income - planned expenses - planned goal contributions).

Acceptance criteria:

- [ ] "Copy from previous month": when the previous month has no plan, nothing changes and the message "Previous month has no plan" is shown; when the current month already has a plan, it is replaced only after confirmation (confirmation dialog "Nadpisać plan?" / "Overwrite the plan?", button "Nadpisz" / "Overwrite"); otherwise it is copied at once.
- [ ] "Set from averages" asks for confirmation (the same "Overwrite the plan?" dialog) when the current month already has a plan.
- [ ] Consistent signs: expenses "left" = plan - real, income "missing" = plan - real. Colour depends on whether the result is favourable.

### Accounts and rates

- Accounts grouped by type: currency, balance in account currency and in base currency, mini trend.
- Net-worth total. Archive account.
- **Account safeguards (BBB-028):** archiving an account whose current balance (after all its transactions) is not zero asks first (confirmation dialog "Zarchiwizować konto?" / "Archive the account?", button "Archiwizuj" / "Archive"): "<name> has a balance of <amount>. Archive anyway? Archived accounts still count in history but are hidden from lists." / "<name> ma saldo <amount>. Zarchiwizować mimo to? ..."; a zero balance archives without asking. An account that is not used anywhere (no transactions or split lines to it, no goal, import profile, import rule or recurring transaction template) shows "Delete" / "Usuń" instead of "Archive"; archived accounts keep "Restore" (and also "Delete" when unused). Delete asks "Delete the account <name>? You can undo it for a few seconds." (BBB-026; confirmation dialog "Usunąć konto?" / "Delete the account?", button "Usuń" / "Delete") and removes the account with its valuations; the backend refuses a used account with `account_in_use`. Toasts: "Account <name> archived." / "restored." / "deleted.".
- Liabilities in v1 are only `borrowed` loans and leasing (ADR-0015). There are no bank credits or mortgages.
- **Credit card (BBB-088, owner decision 2026-11-29):** account type "Karta kredytowa" / "Credit card" (`credit_card`) in the account form, onboarding and the Accounts list (own group). It works exactly like a current account: purchases are expenses from it, the repayment is an ordinary transfer to it, its balance (usually negative) counts in net worth like any account balance. No "repay card" action.
- Market-value updates for investment accounts.
- Rates: current and history, manual edit, "Fetch from NBP" button (when enabled).

Acceptance criteria:

- [x] An account with transactions cannot be deleted, only archived.
- [ ] Changing a rate does not change historical transaction amounts (ADR-0003).

### Properties (BBB-032, BBB-035, ADR-0008, ADR-0014)

Route `/properties`, sidebar item "Nieruchomości" / "Properties", shown only when the Properties module is on. Opening the route with the module off shows a note with a link to Settings instead of the list.

- **List:** active properties grouped by role, "Na wynajem" / "Rental" first, then "Do własnego użytku" / "Own use"; a group without properties is not shown. Sorted by name. Every row starts with the name cell: the name (BBB-036: a link to the property's detail page, sold and handed-over ones too), below it the kind and notes, and (BBB-035) a line "Zakup: <date> · <price>" / "Purchased: <date> · <price>" with whatever of the purchase date and price (in the property currency) is filled in; the line is left out when both are empty. Then the value cell (BBB-033: the latest value with "z <date>" / "as of <date>" below it, or "Dodaj wycenę" / "Add valuation" when there is none; clicking it opens the valuation history), the month figures (BBB-035, below) and the row actions (BBB-083): icon buttons with a tooltip and no text, "Edytuj" / "Edit" (pencil, accessible name "Edytuj: <name>" / "Edit: <name>") and, for sold and handed-over properties, "Cofnij sprzedaż" / "Undo sale" or "Cofnij przekazanie" / "Undo hand-over" (circular arrow, accessible names below). Sell and Hand over are not on the list; they are on the detail page. Columns per group:
  - "Na wynajem" / "Rental": Nazwa / Name, Wartość / Value, Przychody / Income, Koszty / Costs, Wynik / Result, actions;
  - "Do własnego użytku" / "Own use": Nazwa / Name, Wartość / Value, Koszt utrzymania / Cost of living, actions;
  - "Sprzedane i przekazane" / "Sold and handed over" (BBB-074, always shown below the other groups when such properties exist; it replaces "Zarchiwizowane" / "Archived" and its "Show archived" toggle): Nazwa / Name (the kind is followed by the role), Wartość / Value (the latest value, history still editable), Stan / Status ("sprzedana <date> za <price>" / "sold on <date> for <price>", the price in the account currency, or "przekazana <date>" / "handed over on <date>", the note below), W tym miesiącu / This month (the selected month's result of a rental property with "wynik" / "result" below, or the costs of an own-use one with "koszty" / "costs"; "–" after the disposal month), actions Edit and Undo (icons).
- **Month figures (BBB-035):** for the month selected in the KPI bar (the same month as everywhere in the app; the arrows of the KPI bar change it), shown as "Miesiąc: <month>" / "Month: <month>" under the page title. All amounts are in the base currency, rounded to whole units, from the income and expense lines assigned to the property and dated in that month, valued with the rate stored on each transaction (`rate_to_base`, as in the month view and the KPI bar). Transfers never count.
  - **Income** = income lines of the property.
  - **Costs** = operating expense lines of the property (categories of the class "Wydatek bieżący" / "Operating expense").
  - **Result** (rental) = income - costs, shown with a sign: green when positive, orange when negative.
  - **Cost of living** (own use) = the costs of the home in that month, as defined above. Income lines on an own-use home are not shown in the list.
  - **Capital outlays** (categories of the class "Nakład inwestycyjny" / "Capital outlay", e.g. a renovation) are not part of costs, result or cost of living. When a property has any in the month, a small line "nakłady <amount>" / "outlays <amount>" appears under its costs or cost of living. A note under the tables explains this; it starts at the left edge of the tables and runs their full width (TST-031).
  - A property without lines in the month shows "0 zł". BBB-074: a sold or handed-over property counts in the month figures and the totals of every month up to and including its disposal month (its lines stay real income and costs of that month); from the next month on it has no figures and does not count. Its figures show in the "This month" column of its own group.
  - **Summary cards** above the tables (region "Podsumowanie miesiąca" / "Month summary"), shown when the selected month has at least one property with figures (an active one, or BBB-074 one disposed in or after that month): with a rental property "Przychody z najmu" / "Rental income", "Koszty najmu" / "Rental costs" ("bez nakładów inwestycyjnych" / "excluding capital outlays") and "Wynik najmu" / "Rental result" (sums over those rental properties; the result is coloured like the row results: green when positive, orange when negative); with an own-use property "Koszt utrzymania" / "Cost of living" (sum over those own-use properties). The sale price is never part of these figures.
  - The figures refresh after any change to transactions (Quick add included), properties or the month.
  - **Narrow layout:** in a table narrower than 760 px (e.g. 960x640 beside the sidebar) month figures of 1 000 000 or more may wrap between the number and the currency ("10 000 000" / "zł"); smaller amounts never wrap, the "nakłady" / "outlays" line may wrap, and the purchase line under the name wraps instead of being cut; digits of one number never split.
- **Empty state** (no active property): "Dodaj pierwszą nieruchomość" / "Add your first property", a short explanation and an add button.
- **Add / edit dialog** ("Dodaj nieruchomość" / "Add property", "Edytuj nieruchomość" / "Edit property"): name (required, unique among all properties including sold and handed-over ones, case-insensitive), kind ("Nieruchomość" / "Real estate" or "Inne" / "Other"), use ("Na wynajem" / "Rental" or "Do własnego użytku" / "Own use"; default rental), purchase date (optional), purchase price (optional, >= 0), currency (default: base currency), notes (optional, e.g. area or address). Esc or Cancel closes without saving; focus returns to the button that opened it.
- **Sell or hand over (BBB-074, ADR-0020)** replaces Archive. Two buttons at the bottom of the detail page of an active property (BBB-083), below a separator line: "Sprzedaj nieruchomość" / "Sell property" (filled terracotta, `--bad-bg` / `--bad-fg`) and "Przekaż nieruchomość" / "Hand over property" (filled dark, `--ink` / `--bg`; light in dark mode), each with an icon and its text label, so they differ from the green primary and the outlined buttons not only by colour. They open a dialog "Sprzedaj nieruchomość" / "Sell property" or "Przekaż nieruchomość" / "Hand over property" with the property name below the title and a hint:
  - Sell: "Data sprzedaży" / "Sale date" (default today, no later than today), "Cena sprzedaży (<account currency>)" / "Sale price (<account currency>)" (required, >= 0), "Na konto" / "To account" (active accounts except loans, "<name> · <currency>", the first one preselected), "Notatka (opcjonalnie)" / "Note (optional)"; button "Sprzedaj" / "Sell". The price is booked on the account on the sale date as a transaction "Sprzedaż: <name>" / "Sale: <name>" (in the profile language at the time of the sale). It raises the account balance and net worth, but it is not income: the KPI bar, the dashboard, the month view day totals, the budget, the property figures, the detail page and the bills never count it. A price of 0 books nothing. Toast "Sprzedano: <name>." / "Sold: <name>.".
  - Hand over (e.g. a gift): "Data przekazania" / "Hand-over date" (default today, no later than today) and the note; button "Przekaż" / "Hand over". No money moves. Toast "Przekazano: <name>." / "Handed over: <name>.".
  - Both: from the disposal date on the property no longer counts towards net worth (it counts up to the day before; the sale money counts from the sale date, so the two meet on the same day), it leaves the active groups and moves to "Sold and handed over", it is no longer offered in the property field, the bills board, the sidebar badge and the bill trend (as archived properties before). Its history stays: detail page, valuations, past months, transactions. Errors show in the dialog; Esc, "Anuluj" / "Cancel" or a click outside close it and focus returns to the opener. After a sale or hand-over the detail page stays open and refreshes: the two buttons are replaced by the status line under the title ("sprzedana <date> za <price>" / "przekazana <date>" and the note), and focus goes to the page heading.
  - **Undo:** the icon button in the list row, tooltip "Cofnij sprzedaż" / "Undo sale" or "Cofnij przekazanie" / "Undo hand-over" (accessible name "Cofnij sprzedaż: <name>" / "Undo sale: <name>" or "Cofnij przekazanie: <name>" / "Undo hand-over: <name>") asks in a confirmation dialog ("Cofnąć sprzedaż?" / "Undo the sale?" or "Cofnąć przekazanie?" / "Undo the hand-over?", button "Cofnij" / "Undo") "Cofnąć sprzedaż „<name>”? Transakcja sprzedaży zostanie usunięta, a nieruchomość wróci na listę." / "Undo the sale of "<name>"? The sale transaction is deleted and the property returns to the list." (hand-over: "Cofnąć przekazanie „<name>”? Nieruchomość wróci na listę." / "Undo the hand-over of "<name>"? The property returns to the list."), then deletes the sale transaction and makes the property active again; toast "Cofnięto: <name>. Nieruchomość wróciła na listę." / "Undone: <name>. The property is back on the list.". To change a sale (date, price, account), undo it and sell again.
  - **Sale transaction in the month view:** listed under the "Przychody" / "Income" chip with the category line "Sprzedaż nieruchomości" / "Property sale"; it is not included in the day total. The row is a link to the property's detail page (title "Otwórz nieruchomość. Sprzedaż można cofnąć na liście nieruchomości." / "Open the property. The sale can be undone in the list of properties."), not the edit dialog; the backend refuses to edit or delete it (`sale_transaction_locked`, "To jest sprzedaż nieruchomości. Aby ją zmienić, cofnij sprzedaż na liście nieruchomości." / "This is a property sale. To change it, undo the sale in the list of properties."). It is not offered as a description suggestion.
  - **Existing archived properties** (archived before BBB-074, migration 0005) are shown as handed over on the date they were archived, with Undo instead of Restore.
  - Errors: `invalid_date`, `disposal_in_future` ("Data nie może być z przyszłości." / "The date cannot be in the future."), `invalid_sale_price` ("Podaj cenę sprzedaży (0 lub więcej)." / "Enter the sale price (0 or more)."), `account_required`, `account_archived` ("To konto jest zarchiwizowane. Wybierz inne." / "This account is archived. Choose another one."), `missing_rate` (no rate for the account currency on the sale date), `asset_disposed` ("Ta nieruchomość jest już sprzedana lub przekazana." / "This property is already sold or handed over."), `asset_not_disposed`, `not_found`.
- **Valuations (BBB-033):** the value cell of each row (sold and handed-over ones too) is a button named "Wyceny: <name>" / "Valuations: <name>" that opens the dialog of the same title. The dialog has a short hint, a form (valuation date, default today, no later than today (TST-023); value in the property currency, >= 0) with "Dodaj" / "Add", and the "Historia wycen" / "Valuation history" table, newest first: date, kind ("Wycena" / "Valuation", or the badge "Zwiększa wartość" / "Increases value" for capitalised capital expenses, shown as "+<amount>"), value, and for manual valuations the icon buttons "Edytuj wycenę z <date>" / "Edit valuation of <date>" and "Usuń wycenę z <date>" / "Delete valuation of <date>". Edit loads the row into the form (form name "Edytuj wycenę" / "Edit valuation", buttons "Zapisz" / "Save" and "Anuluj edycję" / "Cancel editing"); the date can be changed. A manual valuation cannot be dated after today: the date field does not offer future dates and the backend refuses them ("Wycena nie może mieć daty z przyszłości." / "A valuation cannot be dated in the future.", `valuation_in_future`, TST-023); a future-dated manual valuation stored before TST-023 stays in the list and can be deleted, and saving it again needs a date no later than today. One manual valuation per date: a second one on the same date is refused ("Wycena z tą datą już istnieje. Zmień ją na liście poniżej." / "A valuation with this date already exists. Change it in the list below.", `valuation_date_taken`). Delete needs no confirmation: the toast "Usunięto wycenę z <date>." / "Valuation of <date> deleted." offers "Cofnij" / "Undo" (BBB-026). Saving shows "Wycena zapisana." / "Valuation saved."; every change refreshes the list and the net worth in the KPI bar. Capitalised entries are read-only here (they come from capital lines flagged "increases value", BBB-037): each flagged line is its own row dated with the transaction date, with the badge, the amount in the property currency as "+<amount>" and, under the badge, the transaction description (the category when the description is empty); they change only by editing, deleting or undoing the transaction. Esc or "Zamknij" / "Close" closes the dialog; focus returns to the value button. **Purchase price as the first valuation (BBB-084, replaces the BBB-033 rule that a purchase price is not a valuation):** a property with a purchase price and a purchase date has the row "Cena zakupu" / "Purchase price" dated with the purchase date, showing the price in the property currency and, below it, "zmień w „Edytuj”" / "change it with “Edit”". The row is read-only here (no edit or delete buttons); changing the purchase price or date in the property form moves it and clearing either removes it. It counts like a valuation: the list's value cell shows it ("z <purchase date>"), net worth includes the property from the purchase date (past months change too), later valuations replace it from their date, capital increases add to it. A manual valuation on the purchase date replaces the purchase row. The dialog hint reads "Wartość to ostatnia wycena. Liczy się do majątku netto od dnia wyceny. Cena zakupu z datą zakupu liczy się jako pierwsza wycena; zmieniasz ją w danych nieruchomości." / "... The purchase price with the purchase date counts as the first valuation; change it in the property details.". With no valuations yet (no purchase date or price) the list says "Brak wycen. Bez wyceny nieruchomość nie liczy się do majątku netto." / "No valuations yet. Without one the property does not count towards net worth.", and when only a purchase price is set (no date) the form is prefilled with today and that price; nothing is saved until "Add" is pressed.
- **Value on a day** (net worth): the latest manual valuation dated on or before that day, plus capitalised amounts dated after it and on or before that day (same-day capitalised amounts are treated as already included in that valuation, so a valuation entered on the day of a renovation is taken as the value after it); with no manual valuation, the sum of capitalised amounts; with neither, no value. A capital outlay flagged "increases value" (BBB-037) counts from its transaction date in the list Value, the valuation history, net worth and the detail page's value and yield; a later manual valuation supersedes it. Amounts paid from an account in another currency are converted to the property currency: the line's base amount (stored `rate_to_base`) divided by the property currency's rate on the transaction date. The list shows the same rule over all dates, with the date of the newest row it uses: this can be a future date only for a capitalised increment (a flagged outlay dated in the future) or a manual valuation stored before TST-023. See data-model.md.
- Vehicles are not managed here (Vehicles module, ADR-0016). The property field on transactions is described under Quick-add dialog (BBB-034). The detail page, yield and the 12-month average cost of living are described under Asset detail (BBB-036); capitalised capex is BBB-037; bill schedules on the detail page are BBB-039, bill status BBB-040 and the valuation chart BBB-070.

Acceptance criteria:

- [ ] With the module off there is no sidebar item; turning it on shows the item without restarting.
- [ ] Add and edit a property; the list updates and a toast confirms.
- [ ] Sell a property (BBB-074): date, price and account; the price reaches the account balance and net worth on the sale date, income, result, savings rate and the property figures do not change; the property counts in net worth until the day before and moves to "Sold and handed over" with "sold on <date> for <price>"; undo deletes the sale transaction and restores the property.
- [ ] Hand over a property (BBB-074): date only; no transaction is created; the property leaves net worth from that date and shows "handed over on <date>"; undo restores it.
- [ ] A sold or handed-over property keeps its detail page, valuations, past month figures (up to its disposal month) and transactions; it is no longer offered in the property field.
- [ ] Validation errors: empty name, duplicate name, negative price, invalid date, unknown currency.
- [ ] Valuations (BBB-033): add, edit (value and date) and delete a valuation of a property; the history is newest first, the list shows the latest value with its date, and the KPI net worth changes accordingly; delete can be undone.
- [ ] Month figures (BBB-035): for the selected month each rental property shows income, costs and result, each own-use property its cost of living, in the base currency; capital outlays and transfers are not counted; lines in other months, without a property or of properties disposed before that month are not counted; changing the month in the KPI bar or adding a transaction with Quick add updates the figures and the summary cards.
- [ ] At 960x640 the list fits without horizontal scrolling with long names and large amounts (BBB-035 added columns).
- [ ] A second valuation on the same date is refused with a message (`valuation_date_taken`). An empty value is stopped by the required field and the amount field does not accept "-"; a negative value sent anyway is refused by the backend (`invalid_valuation_value`, "Wpisz wartość równą zero lub większą." / "Enter a value of zero or more."). A date after today is not offered and is refused by the backend (`valuation_in_future`, TST-023).

### Assets panel (equity) (ADR-0008, ADR-0010)

Visible only when the Properties module is on (Settings > Modules). Empty state: short explanation and "Add your first asset".


- Assets grouped by kind (real estate, vehicles, precious metals, securities, other): latest value, change since purchase and over the last 12 months, share of net worth.
- Net-worth composition: accounts, assets, liabilities.
- Add asset; add valuation.

Acceptance criteria:

- [ ] The net-worth figure in the KPI bar includes the latest asset valuations.
- [ ] Archived assets, and sold or handed-over properties (BBB-074), are excluded from net worth from the archive or disposal date on.

### Asset detail (ADR-0008)

Implemented for properties (BBB-036, route `/properties/<id>`): opened from the property name in the list; "Wróć do listy nieruchomości" / "Back to properties" leads back. With the module off it shows the same note as the list; an unknown id (or a vehicle) shows "Nie ma takiej nieruchomości." / "This property does not exist."

- **Header:** the name (h1), then role · kind · notes · purchase line, for a sold or handed-over property (BBB-074) the status line "Sprzedana <date> za <price>" / "Sold on <date> for <price>" or "Przekazana <date>" / "Handed over on <date>" with the note, and "Okres: <first month> – <last month>" / "Period: ..." with the hint "12 miesięcy do miesiąca wybranego na górze" / "12 months up to the month selected at the top".
- **Period:** the 12 calendar months ending with the month selected in the KPI bar (e.g. December 2025 - November 2026); the KPI bar arrows move it. Always 12 full months, so no annualisation is needed. All amounts in the base currency from the lines assigned to the property, valued with the stored `rate_to_base`; transfers never count. The page refreshes after any data change and when the month changes.
- **Cards** (region "Podsumowanie okresu" / "Period summary"):
  - rental: "Przychody, 12 mies." / "Income, 12 months" (with the monthly average), "Koszty operacyjne, 12 mies." / "Operating costs, 12 months" ("bez nakładów inwestycyjnych" / "excluding capital outlays"), "Wynik, 12 mies." / "Result, 12 months" (signed, green / orange), "Rentowność" / "Yield": the 12-month result / the property value on the last day of the period, in the base currency, one decimal (e.g. 5,8%). Without a valuation (or a value of 0) it shows "–" and "Dodaj wycenę, aby policzyć rentowność." / "Add a valuation to calculate the yield."; with a value but no exchange rate for its currency "Brak kursu <currency>, nie można policzyć rentowności." / "No <currency> rate, the yield cannot be calculated."; otherwise the hint names the value and its date;
  - own use: "Koszt utrzymania, <last month>" / "Cost of living, <last month>", "Średnio za miesiąc" / "Average per month" (12-month costs / 12), "Koszty razem, 12 mies." / "Total costs, 12 months", "Wartość" / "Value" (value on the last day of the period in the property currency, "wycena z <date>" / "valuation as of <date>", or "–" and "brak wyceny" / "no valuation").
- **Matrix** "Wynik miesiąc po miesiącu" / "Result month by month" (rental) or "Koszty utrzymania miesiąc po miesiącu" / "Cost of living month by month" (own use), hint "kategorie × miesiące, kwoty w <base currency>": columns "Kategoria" / "Category", the 12 months (short name, the year under the first month and under January; the full month name for screen readers) and "Razem" / "Total"; whole units without the currency, "–" for zero. Rows: rental - income categories, "Przychody razem" / "Total income", operating cost categories, "Koszty razem" / "Total costs", "Wynik" / "Result" (signed; the "Total income" row is left out when the period has no income lines; "Total costs" is always shown); own use - operating cost categories and "Koszt utrzymania" / "Cost of living" (income lines of an own-use home are not shown). Categories sorted by name. Capital outlays are never in the matrix. On a narrow window the matrix scrolls sideways inside its card with the category column fixed; the page itself does not scroll sideways. With no income or cost lines in the period: "Brak przychodów i kosztów przypisanych do tej nieruchomości w tym okresie." / "No income or costs assigned to this property in this period."
- **Capital outlays** "Nakłady inwestycyjne" / "Capital outlays", hint "Pokazywane osobno, nie wchodzą do kosztów ani wyniku." / "Shown separately, not part of costs or the result.": table "Data" / "Date", "Opis" / "Description" (the transaction description, the category below it; the category alone when there is no description), "Kwota" / "Amount" (base currency), newest first, footer "Razem" / "Total". Empty: "Brak nakładów inwestycyjnych w tym okresie." / "No capital outlays in this period." BBB-037: for a rental property a second hint "Wydatek oznaczony „zwiększa wartość” dolicza się do wyceny." / "An outlay marked “increases value” is added to the valuation." follows, and a line flagged "increases value" shows the badge "zwiększa wartość" / "increases value" (with an up arrow) under its description; it stays in this list and in the totals, never in costs or the result.
- **Cost comparison** "Porównanie kosztów" / "Cost comparison", hint "koszty operacyjne w tym samym okresie, aktywne nieruchomości" / "operating costs in the same period, active properties": all active properties of both roles (as in the accepted mockup) plus this one when it is sold or handed over; columns "Nieruchomość" / "Property" (name, role, a bar relative to the highest average), "Średnio / mies." / "Average / month" (12-month operating costs / 12) and "Razem, 12 mies." / "Total, 12 months"; sorted by total, highest first, equal totals by name. This property is highlighted and marked "(ta nieruchomość)" / "(this property)" for screen readers; the other names link to their detail pages. The totals equal the sum of the list's monthly costs over the same 12 months.
- **Show transactions (BBB-038):** "Pokaż transakcje" / "Show transactions" in the header and the month headings of the matrix ("Pokaż transakcje: <month>" / "Show transactions: <month>") open the month view filtered to this property (see Property filter).
- **Bills (BBB-039):** card "Rachunki" / "Bills" (full width, below capital outlays and the comparison), hint "Rachunki, których spodziewasz się dla tej nieruchomości, kwoty w <base currency>." / "Bills you expect for this property, amounts in <base currency>.". A table "Rachunek" / "Bill" (category name, below it e.g. "co 2 miesiące, do 20. · pierwszy okres: Styczeń 2026" / "every 2 months, due day 20 · first period: January 2026"), "Oczekiwana kwota" / "Expected amount" (the fixed amount, or "≈ <average>" with "średnia z 12 mies." / "12-month average" below it) and two icon buttons "Zmień rachunek: <category>" / "Edit bill: <category>" and "Usuń rachunek: <category>" / "Remove bill: <category>". Only schedules that have not ended are listed, sorted by category name. Empty: "Nie ma jeszcze oczekiwanych rachunków. Dodaj rachunek, który przychodzi regularnie, np. prąd co miesiąc." / "No expected bills yet. Add a bill that comes regularly, e.g. electricity every month.". Below, the button "Oczekuj tego rachunku" / "Expect this bill" (not shown for a sold or handed-over property) opens the dialog of the same name (edit: "Zmień rachunek" / "Edit bill"; the property name below the title):
  - "Kategoria" / "Category": active operating expense categories by name (the schedule's own category stays listed when it was archived); a new bill preselects the first category without a bill on this property. "Dni tolerancji" / "Grace days" (0-60, default 7) next to it, hint "Ile dni po terminie poczekać, zanim rachunek zostanie uznany za brakujący." / "How many days after the due day to wait before the bill counts as missing.";
  - "Jak często" / "How often": "co miesiąc" / "monthly", "co 2 miesiące" / "every 2 months", "co kwartał" / "quarterly", "co rok" / "yearly"; "Termin (dzień miesiąca)" / "Due day (day of month)" 1-31 (default 10); "Pierwszy okres" / "First period", a month (default the current calendar month); a hint about short months and counting periods from the first one;
  - "Oczekiwana kwota" / "Expected amount": radio "Średnia z 12 miesięcy: ≈ <amount>" / "12-month average: ≈ <amount>" (default; "Średnia z 12 miesięcy (brak wydatków w tym okresie)" / "12-month average (no expenses in this period)" when it is 0) or "Stała kwota" / "Fixed amount" with the field "Kwota (<base currency>)" / "Amount (<base currency>)"; the hint names the 12 months used (the page period);
  - "Zapisz" / "Save" shows the toast "Zapisano rachunek." / "Bill saved."; errors show in the dialog; Esc, "Anuluj" / "Cancel" or a click outside close it and focus returns to the opener;
  - remove: a schedule whose first due date is before today is ended, not deleted: after the confirmation dialog ("Zakończyć rachunek?" / "End the bill?", button "Zakończ" / "End") "Zakończyć rachunek „<category>”? ..." / "End the bill “<category>”? ..." it gets `active_to` = today, disappears from the card and the toast says "Zakończono rachunek: <category>, ostatni dzień <date>." / "Bill ended: <category>, last day <date>."; any other schedule is deleted at once with the undo toast "Usunięto rachunek: <category>." / "Bill removed: <category>.";
  - BBB-040: a column "Stan, <month>" / "Status, <month>" (the month selected at the top) shows each listed bill's status for that month (see Bills control) with "termin <date>" / "due <date>" below it when the month has a due date; a bill with no period in that month (e.g. it starts later) shows "Brak terminu w tym miesiącu" / "Not due this month". A sold or handed-over property's page shows the statuses of its bills too, although the board, the badge and the dashboard leave such properties out (BBB-074 keeps the archived rule; its bill schedules are not ended automatically).
- Not yet: the valuation chart (BBB-070), links from single matrix cells to transactions, a bill warning on the properties list.

General description (all roles):

Content depends on the asset role (ADR-0014):

- `own_use`: monthly cost of living for this place by category, for comparison. No P&L, no yield.
- `rental`: P&L for the selected period: income (e.g. rent) - operating costs, capital outlays shown separately, yield.
- `vehicle`: running costs by category (fuel, insurance, service).

For all roles:

- Category x month matrix for this asset (gas, electricity, rent, internet, insurance, fuel ...).
- Bills status for the current and previous periods (paid / missing / unusual), when bill schedules exist. "Expect this bill every N months" creates a schedule.
- Valuation history chart, list of capital outlays.

Acceptance criteria:

- [ ] Every number links to the underlying transaction lines (not in BBB-036).
- [ ] Properties (BBB-036): the name in the list opens the detail page; the matrix shows per category and month the property's income and operating costs for the 12 months up to the selected month, with totals, the monthly result (rental) or cost of living (own use); capital outlays appear only in their own list; transfers, other properties' lines and lines outside the period are not counted; amounts in foreign currencies use the stored rate; the yield is the 12-month result / the value at the end of the period, "–" without a valuation; the comparison lists active properties with average monthly operating costs; changing the month in the KPI bar moves the period; at 960x640 the page has no horizontal scroll (the matrix scrolls inside its card).
- [ ] A capital line flagged "increases asset value" appears in the valuation history.

### Bills control (ADR-0008)

Visible once at least one bill schedule exists.

- One table across all assets: asset x expected bill (category) with the status of the last periods.
- Filters: missing only, unusual only.
- Schedule editor per asset: category, frequency, due day, expected amount (or 12-month average), grace days. Implemented on the property detail page (BBB-039, see Asset detail). The unusual threshold stays a fixed 20% and there is no "every 6 months" frequency (the schema has no column or value for them).

Built in BBB-040 (route `/bills`, Properties module on; with the module off it shows the Properties "module off" note):

- **Statuses** for each bill and month (rules in the data model, "Bill status"): "Zapłacone" / "Paid", "Zapłacone po terminie" / "Paid late" (TST-029: paid in the bill's period, but after the due date plus the grace days; it counts as paid: not in the badge, the dashboard card or the "missing" filter, and in the summary's "paid"), "Brakuje" / "Missing" (no expense in the category on the property by the due date plus the grace days), "Nietypowa kwota" / "Unusual amount" (paid, but more than 20% away from the expected amount: the fixed amount, or the 12-month average before the period), "Przed terminem" / "Not yet due", "Nie dotyczy" / "Not applicable" (marked by the user), "Brak terminu w tym miesiącu" / "Not due this month". A bill counts as paid when an expense line is dated in its period (TST-029): the period ends on the last day of its due month, or on the deadline (due date + grace days) when that is later, and starts the day after the previous period ends. So a bill due on the 10th and paid on the 29th of the same month counts for that month as paid late; a bill due on the 28th and paid on the 3rd of the next month with 7 grace days counts for its own month as paid; a payment after the period's end counts for the next period. For bills every 2 or 3 months or yearly the period covers the months since the previous due month. A payment made while its own period is already paid pays the next period ahead (TST-029 reopened): with October paid, a second payment on 25 October pays November; with October unpaid, it pays October (paid late after the deadline). Partial payments in one period add up first: the period is paid ahead only once its payments reach 80% of the expected amount (or it has any payment when there is no expected amount yet). A payment in a month marked not applicable stays in that month and does not pay the next one; a payment moved by hand never moves the other payments. A payment never moves automatically to an earlier period or more than one period ahead; the user can move it by hand in the details. When several payments are in one period, their sum is compared with the expected amount and the earliest decides between paid and paid late. An unusual amount wins over paid late. Amounts in the base currency.
- **Header:** "Kontrola rachunków" / "Bills control" with a summary for the selected month "<Month year> – zapłacone: n, brakujące: n, z nietypową kwotą: n, przed terminem: n" / "<Month year> – paid: n, missing: n, unusual amount: n, not yet due: n", and the property filter (BBB-038; note "Tylko: <name>. Plakietka w panelu bocznym liczy wszystkie nieruchomości." / "Only <name>. The badge in the sidebar counts all properties.").
- **Filters** (button group "Filtr rachunków" / "Bill filter", pressed state): "Wszystkie (n)" / "All (n)", "Tylko brakujące (n)" / "Missing only (n)", "Tylko nietypowe (n)" / "Unusual only (n)": a bill is listed when any of the six shown months has that status.
- **Table** "Rachunki z ostatnich 6 miesięcy" / "Bills over the last 6 months" (hint about the period, the base currency and choosing a cell): columns "Nieruchomość · rachunek" / "Property · bill" (category name, below it the property name as a link to its page and the rule, e.g. "co miesiąc, do 15."), "Oczekiwana" / "Expected" (for the selected month: the fixed amount, "≈ <average>", or "brak średniej" / "no average yet"), then the 6 months ending with the month selected at the top (short name, year under the first month and January; full name for screen readers). The KPI bar arrows move the window. Rows whose selected month is missing or unusual are tinted. Each cell shows an icon and a short text ("OK", "późno" / "late" with a check mark and an outline, "brak" / "missing", "kwota" / "amount", "n/d" / "n/a"; a clock for not yet due; a dashed empty box for no due date), so status never relies on colour alone. Every cell with a due date is a button named "<bill>, <property>, <Month year>: <status>" that opens the details panel. Only bills of active properties whose range overlaps the 6 months are listed. On a narrow window the table scrolls sideways inside its card with the first column fixed; the page does not.
- **No legend (BBB-087):** the legend under the table is removed. Every cell carries its status as a native tooltip (`title`, not a CSS tooltip, so the sideways-scrolling table card cannot clip it; same approach as BBB-083): "Zapłacone" / "Paid", "Zapłacone po terminie: po terminie i dniach tolerancji, ale w okresie rachunku" / "Paid late: after the due day and grace days, but within the bill's period", "Brakuje: po terminie i dniach tolerancji" / "Missing: past the due day and grace days", "Nietypowa kwota: różni się o ponad 20% od oczekiwanej" / "Unusual amount: more than 20% away from the expected one", "Nie dotyczy w tym okresie" / "Not applicable this period", "Przed terminem: termin jeszcze nie minął" / "Not yet due", "Brak terminu w tym miesiącu" / "Not due this month". The accessible names stay "<bill>, <property>, <Month year>: <status>" (e.g. "Gaz, Flat A, październik 2026: Zapłacone po terminie" / "Gas, Flat A, October 2026: Paid late"), and the short texts in the cells stay, so the status never relies on colour alone. The hint above the table says to point at a cell to see what its status means.
- **Details** (region "Szczegóły" / "Details", heading "<bill> · <property>, <Month year>", close button "Zamknij szczegóły" / "Close details"): "Stan" / "Status", "Termin" / "Due date", "Brakujący po" / "Missing after" (due date + grace days), "Zapłacono" / "Paid" (sum, "–" when nothing), "Oczekiwano" / "Expected" (with "średnia z 12 mies. przed okresem" / "12-month average before the period" for an average), the list "Płatności w tym okresie" / "Payments in this period" (TST-029, when the period has payments; see below), the button "Nie dotyczy w tym okresie" / "Not applicable this period" (missing, unusual and not yet due months; not for paid or paid late) or "Przywróć ten okres" / "Count this period again" (marked months), and a link to the property. Marking shows the toast "Oznaczono jako „nie dotyczy”: <bill> · <property>, <Month year>." / "Marked not applicable: ..."; unmarking "Rachunek znów się liczy: ..." / "Counted again: ...". A marked month is no longer missing or unusual anywhere (board, badge, dashboard).
- **Assigning a payment to another period (TST-029 reopened):** the details list the payments assigned to the period, by date: date, description, amount in the base currency and, for one moved by hand, the tag "przypisana ręcznie" / "assigned by hand". Each payment has a list "Przypisz do okresu…" / "Assign to period…" (accessible name "Przypisz płatność z <date> (<amount>) do innego okresu" / "Assign the payment of <date> (<amount>) to another period") offering the due months among the two periods before and the two after (e.g. September, October, December, January for November of a monthly bill; never before the bill's start or after its end). Choosing one stores the assignment, shows "Płatność z <date> przypisana do: <Month year>." / "Payment of <date> assigned to <Month year>." and refreshes the board, the badge and the dashboard; focus goes to the details heading. A payment assigned by hand also has the button "Przywróć automatyczne" / "Back to automatic" (accessible name "Przywróć automatyczne przypisanie płatności z <date> (<amount>)" / "Back to automatic for the payment of <date> (<amount>)"), toast "Płatność z <date> znów jest przypisywana automatycznie." / "Payment of <date> is assigned automatically again.". To undo a move, open the period the payment went to. A note under the list explains the automatic rule. The assignment stays when the transaction is edited, disappears when it is deleted (and comes back with Undo), and is ignored when the transaction no longer pays the bill or the month is no longer due.
- **Empty states:** no schedules: "Nie ma jeszcze oczekiwanych rachunków. Dodaj je na stronie nieruchomości przyciskiem „Oczekuj tego rachunku”." / "No expected bills yet. Add them on a property page with “Expect this bill”." with "Przejdź do nieruchomości" / "Go to properties"; none in the 6 months (or for the filtered property): "Brak oczekiwanych rachunków w tych miesiącach." / "No expected bills in these months."; none for the filter: "Żaden rachunek nie pasuje do filtra." / "No bill matches the filter."
- **Dashboard** (BBB-040): with the Properties module on, a card "Brakujące rachunki w tym miesiącu" / "Missing bills this month" (hint "<Month year>: brakujące i z nietypową kwotą" / "<Month year>: missing and with an unusual amount", link "Wszystkie rachunki" / "All bills" to the board) between the KPI cards and the charts lists the selected month's missing bills first, then the unusual ones: status, property (link) · bill, "termin <date>" / "due <date>". It follows the property filter and is hidden when nothing is missing or unusual.
- **Bills from recurring transactions (BBB-041):** a recurring transaction pays a bill when it is an expense with the bill's property and category (any line of a split); there is no separate link to set. Confirming its occurrence ("Dodaj" / "Add" in the Month view or the button below) creates the expense and the period turns "Zapłacone" / "Paid" (or "Zapłacone po terminie" / "Paid late" when the occurrence is after the deadline, or "Nietypowa kwota" / "Unusual amount"); an automatic rule does it on its own when it runs; "Pomiń" / "Skip" adds nothing, so the period stays missing or not yet due. Shown in:
  - Details panel: for a missing or not yet due period of a bill that has not ended, with a due, unconfirmed occurrence of such a rule dated in the period: "Płatność cykliczna" / "Recurring payment" "<description>, <date>" and the primary button "Potwierdź płatność z <date>" / "Confirm the payment of <date>"; it confirms that occurrence, shows "Dodano płatność: <bill> · <property>, <Month year>." / "Payment added: ..." and refreshes. Automatic rules are not offered (they run at start).
  - Property page Bills card: under the rule, "Płatność cykliczna: <descriptions>" / "Recurring payment: <descriptions>" (description, or the category name when empty) for each linked rule that has not ended.
  - Month view "To confirm" rows and the Settings recurring list: "Opłaca rachunek: <category> · <property>" / "Pays the bill: <category> · <property>" (Properties module on; only bills that have not ended; not on an ended rule in Settings).
  - Quick add: with "Powtarzaj" / "Repeat" set on an expense whose property and category (or a split line's) match an open bill: "Opłaci rachunek: <category> · <property>. Każda potwierdzona płatność oznaczy go jako zapłacony." / "Will pay the bill: <category> · <property>. Each confirmed payment marks it as paid." (status text).
- **Bill trends (BBB-042):** a card "Trend rachunków" / "Bill trends" at the bottom of the board (below the details panel) draws one bill over time per property, e.g. Gas in Flat 2 vs Flat 3:
  - Period buttons (group "Okres trendu" / "Trend period", pressed state): "12 mies." / "12 months" (default) and "24 mies." / "24 months", ending with the month selected at the top; the KPI bar arrows move it. The choice is kept while the page is open.
  - Select "Rachunek" / "Bill": the categories that have a bill schedule on an active property overlapping the period (ended schedules too), by name; the first one is chosen by default. Hint: "Suma płatności rachunku w każdym miesiącu kalendarzowym, w <currency>, dla nieruchomości, które go oczekują. Miesiąc bez płatności nie ma punktu." / "The bill's payments in each calendar month, in <currency>, for the properties that expect it. A month without a payment has no point."
  - Values: per calendar month (by transaction date), the base-currency sum of the operating expense lines with that property and category (same lines as the bill status; transfers and capital lines never count). One series per property that has a schedule of that category; properties without one are not drawn.
  - Line chart (inline SVG, no library): y axis from 0 with 5 gridlines in the base currency, month names on the x axis (every other one at 24 months) with the year under the first label of each year. Each property has its own colour (`--series-1..6`, light and dark values), dash pattern and marker shape (filled circle, square, triangle, diamond, then hollow circle and square), so series never rely on colour alone. Points are joined across months without a payment (bimonthly and quarterly bills stay one line). A legend list "Legenda trendu" / "Trend legend" shows the line, marker and property name. Hovering shows a crosshair and a tooltip with the month and each property's amount (mouse only; the table is the accessible equivalent).
  - The chart is an image named "<bill>: kwoty miesięczne według nieruchomości" / "<bill>: monthly amounts by property" with the description "<Month year> – <Month year>, kwoty w <currency>. Nieruchomości: <names>. Te same wartości są w tabeli." / "<Month year> – <Month year>, amounts in <currency>. Properties: <names>. The same values are in the table."
  - Button "Pokaż tabelę" / "Show table" (`aria-expanded`; "Ukryj tabelę" / "Hide table" while open) shows a table with the chart's name as its caption: rows per month ("Miesiąc" / "Month", full month name), a column per property, exact amounts with 2 decimals, "–" for a month without a payment.
  - Property filter (BBB-038): only the filtered property's series and the bills it has; colours stay those of the unfiltered chart. An archived property (filter or not) has no trend, like the board.
  - Empty states: no bill in the period (or for the filtered property): "Brak oczekiwanych rachunków w tym okresie." / "No expected bills in this period."; a bill without any payment in the period: "Brak płatności tego rachunku w tym okresie." / "No payments of this bill in this period." (legend and table still shown, no chart).
  - Not built: the expected amount as a reference line (it differs per property and would double the lines), a trend on the property page.
- Not built: adding a schedule from the board (the mockup's "Oczekuj nowego rachunku" and side editor; schedules are edited on the property page), the bill warning on the properties list rows (coordinator decision: skipped).

Acceptance criteria:

- [x] Missing and unusual bills are also counted in a badge on the sidebar item (BBB-040, selected month).
- [x] Marking a bill as "not applicable this period" removes the alert (BBB-040).

### Loans (ADR-0015, module Loans and leasing)

Empty state: short explanation and "Add a loan".

- Two lists: "Lent" (someone owes me) and "Borrowed" (I owe someone).
- Per loan: counterparty, remaining amount, last repayment, due date (overdue marked with text and colour).
- Actions:
  - "Lend" / "Borrow": creates the loan account and the first transfer;
  - "Record repayment": a transfer to or from a chosen bank account;
  - "Write off": on a `lent` loan an expense in category "Loan write-off"; on a `borrowed` loan an income in category "Umorzenie pożyczki" / "Loan forgiven" (owner decision 2026-11-29, ADR-0015 amendment).
- Settled loans (balance 0) are archived automatically and listed under "Settled".

Acceptance criteria:

- [ ] `lent` balances add to net worth, `borrowed` balances subtract from it.
- [ ] An existing loan can be entered with its current remaining amount (opening balance).

### Vehicle page (ADR-0016, module Vehicles)

- Costs by category per month and per year: fuel, insurance, service, tyres, leasing, parking, tolls, other.
- Cost per km (when odometer readings exist).
- Fuel log:
  - optional fields on a fuel expense: litres, odometer, full tank;
  - average consumption (l/100 km) and the price-per-litre trend.
  
  Until there are two full-tank fills with odometer readings, the page explains what is missing.
- Reminders by date and/or mileage (OC/AC renewal, technical inspection, oil service, tyre change), with repeat. Upcoming and overdue reminders also appear on the Dashboard.
- Leasing contract (when the Loans and leasing module is on):
  - instalment, instalments paid / total, buyout;
  - remaining obligation.
  
  Instalments are ordinary "Leasing" expenses and can be generated by a recurring transaction.
- Comparison of vehicles side by side: cost per month, cost per km, consumption.

Acceptance criteria:

- [ ] Fuel fields appear only on lines with category "Fuel" and a vehicle selected. All are optional.
- [ ] With exactly one vehicle, fuel lines default to it.
- [ ] The remaining leasing obligation is included in net worth as a liability.

### CSV import

Wizard in 3 steps:

1. choose file and account,
2. map columns (date, description, amount, separator, encoding, date format),
3. preview with auto-assigned categories (and assets, when the Properties or Vehicles module is on) and flagged duplicates.

Acceptance criteria:

- [ ] Mapping remembered per bank or account.
- [ ] Rules: "description contains X" (optionally per account) -> category Y, asset Z, tags. Rules can be created from the preview. Details: "Import rules (BBB-061)" below.
- [ ] Duplicate detection (date + amount + description + account), skipped by default.

### Import rules (BBB-061)

Owner decisions 2026-11-29.

- **Rule:** "description contains X" -> category Y, with an optional account (the rule applies only to rows of that account), an optional asset (property or vehicle, only when the module is on) and optional tags (when tags exist). Matching ignores letter case, Polish diacritics, leading and trailing spaces and repeated spaces ("ZABKA  " matches "żabka"). Only `contains` is offered; `match_type = regex` stays unused.
- **Order:** when several rules match, the one with an account wins over one without, then the longer pattern, then the newer rule. One rule per row; no chaining.
- **Where rules apply:** the CSV import preview (BBB-060) fills category, asset and tags from the winning rule; the row shows which rule was used and the user can change it. Rules do not act in Quick add (it keeps its own suggestion from the last transaction, BBB-034).
- **Offered after a manual choice:** when the user changes the category of a row in the CSV preview, a small prompt asks "Zawsze przypisuj „<opis>” do <kategoria>?" / "Always assign "<description>" to <category>?" with the pattern prefilled (the normalised description, editable), "tylko dla konta <konto>" / "only for account <account>" (off by default) and the buttons "Utwórz regułę" / "Create rule" and "Nie teraz" / "Not now". The rule is applied at once to the other rows of the preview that match it and are not changed by hand.
- **Management:** Settings, finance part (BBB-081), "Reguły importu" / "Import rules": list with pattern, account, category, asset, tags; add, edit, delete (confirmation dialog, no undo). Empty state explains what rules are for and offers "Zaproponuj reguły z historii" / "Suggest rules from history".
- **Rules from history (P4):** "Suggest rules from history" reads all income and expense lines of the profile, groups them by normalised description and proposes a rule for every description with at least 3 lines whose most used category covers at least 80% of them. When the dominant category differs between accounts, it proposes one rule per account instead. Descriptions that already have a rule are skipped. The proposals are shown as a checklist (description, category, account, number of lines; all ticked) with "Utwórz zaznaczone" / "Create selected". Available at any time; the Excel import report links to it.
- **Categories and accounts:** merging a category moves its rules to the target; a category or account used by a rule cannot be deleted (it is "in use", like other references) and the message names the rules; rules pointing to an archived category or account are kept, marked in the list and not applied.

Acceptance criteria:

- [ ] A rule with an account wins over a rule without one; with equal scope the longer pattern wins.
- [ ] "żabka", "Zabka" and "ZABKA " are matched by the pattern "zabka".
- [ ] When the most used category of a description differs between accounts, one rule per account is proposed.

### Excel import (BBB-062, temporary)

Owner decisions 2026-11-29 ([ADR-0021](../decisions/ADR-0021-temporary-excel-importer.md)).

**Temporary feature.** It exists so that the owner and the client can move their own Excel files (template v3 and its later versions) into the app. It will be retired in one of the next versions after both migrations (Ideas: "Retire the old Excel importer"). The code is kept separate so it can be removed in one step: one Rust module, one dialog component, its i18n keys and the spreadsheet-reading dependency. No other feature may depend on it.

- **Entry:** the Import view's "Importuj stary plik Excel" / "Import old Excel file" button is enabled. A line under it says that the import always creates a new profile. The import never writes into an existing profile.
- **Flow:**
  1. choose an `.xlsx` file;
  2. the file is checked; a file that is not a budget file in this layout is refused with "Ten plik nie wygląda na budżet w formacie Excela z szablonu." / "This file does not look like a budget made from the Excel template."; a file without cached formula values (saved by a tool that does not calculate) with "Otwórz plik w Excelu, zapisz go i spróbuj ponownie." / "Open the file in Excel, save it and try again.";
  3. a short summary before importing: number of accounts, categories, currencies, months, income, expense and transfer rows, plus the profile name (default: the file name without extension, editable, required) and avatar;
  4. "Importuj" / "Import" creates the profile and imports everything in one database transaction, with progress while NBP rates are fetched;
  5. the import report (below) opens; the new profile is opened.
  If anything fails, the new profile is removed and the error is shown; no half-imported profile is left. An unwanted result is removed with the normal profile delete (BBB-069).
- **New profile:** onboarding is skipped; the base currency is the first currency of the Meta rates with rate 1; the profile gets the categories from the file and no default income or expense categories.
- **What is read (the importer is general for files made from the template; it does not assume particular account or category names):**
  - Meta tables `financial_products` (name, type, currency, notes), `revenues`, `expenses`, `exchange_rates`;
  - Podsumowanie: the opening balance column `BO` of table `Konta_podsumowanie`, matched to accounts by name;
  - every sheet with register tables, found by the table name prefix and the header row (`przych_szcz` income, `wydatki_szcz` expenses, `transfery` transfers; generated suffixes ignored), so any number of month sheets in any order works;
  - the Plan columns of the month category tables (budget plans).
  Everything else is ignored: Dokumentacja, the rest of Podsumowanie, cells outside the tables, the empty template sheet, extra sheets of the user (e.g. project lists). Ignored sheets are named in the report.
- **Accounts:** all accounts from Meta, none archived or skipped, names trimmed (`"Gotówka PLN "` = `"Gotówka PLN"`). Type by keywords in the Meta type, ignoring case and diacritics: "karta kredytowa" -> `credit_card` (BBB-088); "oszcz" -> `savings`; "gotówka" -> `cash`; "inwest" -> `investment`; anything else (also "pożyczka", "kaucja") -> `current`, and the report lists the accounts whose type should be checked. Meta notes -> account notes. Opening balance = BO (empty or not a number = 0, reported), opening date = the first day of the earliest month with data. A currency that the app does not know is added as a manual-rate currency (BBB-082).
- **Categories:** all income and expense categories from Meta, none archived or skipped, names trimmed, matched case-insensitively within their kind (so income "prezenty" and expense "Prezenty" are two categories). Expense class: operating. A category used in a row but missing from Meta is created and reported.
- **Transactions:**
  - income and expense rows become one-line transactions: date, description, category, account, amount;
  - transfer rows become transfers with the source amount `Kwota` and the target amount `Kwota - dokąd`; the `Kurs` column is never used; the transfer type (Zwykły, Oszczędność, Inwestycja, Przewalutowanie) is dropped (ADR-0006, ADR-0009); a transfer between two accounts of the same currency with different amounts uses `Kwota` and is reported;
  - amounts are the cached cell values (also for formulas), rounded to 2 decimals;
  - the row date is used, also when it lies outside the sheet's month.
- **Rows that are not imported (all listed in the report with sheet, row number, description and reason):** amount 0 or empty; negative amount; no date or a date that cannot be read; account missing or not in Meta; income or expense without a category; transfer from and to the same account.
- **Exchange rates:** each foreign-currency row gets the NBP rate of its date (table A, the last published rate on or before the date), fetched in ranges per currency, not per row, and stored in the rate history (ADR-0003). When NBP cannot be reached or does not publish the currency, the row uses the Meta rate of that currency and the report says so.
- **Budget plans:** numeric Plan values become the month's budget for that category; text and empty cells are skipped (text reported).
- **Not converted, left to the user (named in the report's "To check" part):** loans (accounts and income categories are imported as they are; the user can move them to the Loans module), large purchases booked as expenses, Saving/Investment transfer types, project sheets.
- **Import report:** plain text in a dialog with "Kopiuj" / "Copy", "Zapisz jako plik…" / "Save as file…" (`.txt`) and "Zamknij" / "Close"; reopened from the Import view as "Ostatni raport importu" / "Last import report" (stored in the profile until the profile is deleted). Sections, in Polish or English by the app language:
  1. summary: file name, date, counts of accounts, categories, currencies, transactions by kind, plans;
  2. not imported: one line per row (sheet, row, description, amount, reason);
  3. warnings: dates outside the sheet's month; dates in another year than most rows or in the future (probable typos); rates taken from the file instead of NBP; accounts with a guessed type; categories created from rows; same-currency transfers with different amounts; text in plan cells;
  4. balance check: for every account, the app's balance at the end of the last imported month next to the closing balance (`BZ`) in the last month sheet of the file, and the difference; only accounts with a difference larger than 0.01 are listed (expected differences: skipped rows, NBP instead of file rates for base values);
  5. to check: ignored sheets, the items in "Not converted" above, and a pointer to "Suggest rules from history" (BBB-061).
- **Scale:** a year of about 2000 rows imports in under 10 seconds, NBP download excluded.

Acceptance criteria:

- [ ] An invented file in the template layout imports into a new profile with all its accounts and categories, nothing archived.
- [ ] Rows with amount 0, no date or an unknown account are not imported and are listed in the report.
- [ ] The balance check lists no differences for an account whose rows were all imported in PLN.
- [ ] A failed import leaves no new profile behind.
- [ ] The feature is in its own module and component; removing them and the dependency leaves the rest of the app building and passing its tests.

### Settings

- **Two parts (BBB-081):** one sidebar item "Ustawienia" / "Settings" opens the app part; a switch next to the "Ustawienia" / "Settings" heading (a group of two links, accessible name "Części ustawień" / "Settings sections", the current one marked `aria-current="page"`) moves between the parts. Both parts keep the heading "Ustawienia" / "Settings", and the sidebar item stays highlighted in both.
  - "Aplikacja" / "App", route `/settings`: General (language, theme, show profile picker on start, current profile), Modules with Exchange rates (NBP toggle), Backups, Export to CSV (and the Excel import placeholder).
  - "Finanse" / "Finances", route `/settings/finance`: Categories, Recurring transactions; later property categories (BBB-086) and property types (BBB-085), and import rules.
  - Links and hints: "Przejdź do Ustawień" / "Go to Settings" (module off on Properties, property page, Bills) opens the app part, where Modules are. Hints that send the user to categories or recurring transactions name the finance part: "w Ustawieniach, w części Finanse" / "in Settings, under Finances" (recurring note in Quick add, onboarding categories hint, no operating expense category on a property's bill form). The Help tour's settings step names both parts.
- **Categories:** separate lists for income and expense categories (ADR-0011): add, rename, reorder, subcategories, expense class (operating by default; set once per category), archive, merge (BBB-076: a used category row shows a merge icon button, tooltip "Scal z" / "Merge into", accessible name "Scal z…: <name>" / "Merge into…: <name>", next to Archive; clicking it, or Enter / Space on it, replaces the icon with the list "Scal z…" / "Merge into…" of the other active categories of the same kind, focused and opened; Esc or leaving the list closes it without merging, and Esc returns focus to the icon. Picking a category asks first in a confirmation dialog "Scalić kategorie?" / "Merge the categories?", message "Move all transactions from "<from>" to "<into>" and archive "<from>"?", button "Scal" / "Merge"; Cancel (or a refused merge) leaves nothing selected and puts focus back on the merge icon; after a merge focus moves to the merge icon of the next used row, or to the "Kategorie" / "Categories" heading when there is none).
- **Accounts and assets:** rename, reorder, archive.
- **Currencies and rates:** base currency, currency list, NBP download toggle.
- **Recurring transactions:** a transaction template and a schedule (e.g. monthly on the 10th). Created as "to confirm" by default, with an auto-save option. Delete asks first in a confirmation dialog ("Usunąć transakcję cykliczną?" / "Delete the recurring transaction?", message "Transakcje już dodane zostaną, nowe nie będą tworzone. Tego nie można cofnąć." / "Transactions already added stay; no new ones are created. This cannot be undone.", button "Usuń" / "Delete"); there is no undo.
- **Modules:** Properties, Vehicles, Loans and leasing, Goals. One toggle each, all off by default (ADR-0014). Turning a module off hides its views; it does not delete data.
- **Language:** Polski / English (ADR-0012).
- **Import rules.**
- **Backups:** automatic backup on start or daily (keep last N), manual backup and restore, folder choice. Restore asks first in a confirmation dialog ("Przywrócić kopię?" / "Restore the backup?", message "Restore backup <name>? Current data will be saved as a separate backup first.", button "Przywróć" / "Restore"). Per profile (`Documents/Bad Boy Budget/backups/<profile id>/` by default).
- **Backup folder (BBB-029, BBB-078):** backups always go to `Documents/Bad Boy Budget/backups/<profile id>/` (under `BBB_DATA_DIR` when set); the folder cannot be changed (the choice from BBB-029, the copy of existing backups and the unavailable-folder fallback of TST-012 were removed in BBB-078). Settings > Backups shows "Backup folder" / "Folder kopii" with this path, read-only. The daily backup, "Back up now", the backup list, restore, "Open folder" and the last backup before deleting a profile all use it; the newest 30 are kept and pruning only touches the app's own files (`backup-YYYY-MM-DD-HHMMSS[-suffix].db`).
- **Profiles that had a custom folder (BBB-078):** on the first opening after the update the stored folder is ignored, the daily backup goes to the default folder, and a warning toast that stays until closed says once where backups go now: "Wyboru folderu kopii już nie ma, więc kopie nie są już zapisywane w <old folder>. Od teraz trafiają zawsze do <default folder>. Dotychczasowe kopie w <old folder> zostały na miejscu." / "Choosing a backup folder is no longer available, so backups are no longer saved in <old folder>. From now on they always go to <default folder>. Existing backups in <old folder> were not moved." (<old folder> is the former effective folder `<chosen>/<profile id>`). The stored setting is then removed, so the message does not come back. If the daily backup fails that time, the error toast is shown instead and the message comes on a later opening; it is also shown for a profile without accounts (no daily backup is made then). Restoring a backup made while a custom folder was set removes the setting again without a message. Any failure of the daily backup shows an error toast "Today's automatic backup failed: <error>" / "Nie udało się wykonać dzisiejszej automatycznej kopii: <error>" that stays until closed.
- **Export:** CSV and Excel (transactions, summaries).
- **Appearance:** light / dark / system. Visual direction fixed to A "Sage".

### Goals (ADR-0009, optional)

Empty state when there are no goals; nothing about goals is shown elsewhere until the first goal exists.

- Name, target amount, optional date, optional linked account.
- Progress from allocations. Expense lines can be "paid from goal", which releases the amount.

### Tags

- Free labels on transactions; filtering and reports by tag.

## Implementation status

Milestone 1 (foundation), 2026-11-27:

- [x] Database schema for all of v1, with migrations; calculation views `account_movements` and `line_values`; Rust unit tests.
- [x] Welcome screen with language choice (seeds the default categories in that language).
- [x] KPI bar on every screen; sidebar; light, dark and system theme; Polish/English switch.
- [x] Dashboard: year KPIs, monthly income vs expenses, net worth trend, expenses by category, category x month map.
- [x] Month: transaction list grouped by day, kind filters, search, budget sidebar, account opening and closing balances.
- [x] Quick-add dialog: income, expense, transfer (including currency exchange), `N` shortcut, Enter / Ctrl+Enter (shown on the buttons: "Save (Enter)", "Add another (Ctrl+Enter)"), description suggestions, remembers the last account; edit and delete.
- [x] Budget: plan per category, copy the previous month, set from averages, left to allocate.
- [x] Accounts and rates: accounts by type, archive, manual exchange rates, loan accounts (when the Loans module is on).
- [x] Settings: language, theme, module toggles, categories (income/expense tabs, rename, class, archive, delete unused, merge). A category used by transaction lines, a budget plan, a recurring transaction rule or a bill schedule (BBB-039) counts as used: it can be archived or merged (merging moves lines, rules and bill schedules to the target category and drops its plans), not deleted; the usage label adds "plan" / "recurring" / "rachunek" ("bill") when the category has no lines but is used by a plan, a rule or a bill schedule. A merge is refused when the property has a bill schedule in both categories with overlapping periods: "Nie można scalić: obie kategorie mają oczekiwany rachunek tej samej nieruchomości w tym samym okresie. Zakończ lub usuń jeden z nich na stronie nieruchomości i spróbuj ponownie." / "Cannot merge: both categories have an expected bill for the same property in the same period. End or remove one of them on the property page and try again." (nothing is changed).
- [x] Amount inputs accept only digits and one decimal separator (fix after the first manual test, 2026-11-28).

Milestone 2 (everyday use), 2026-11-28:

- [x] Recurring transactions: "Repeat" in the quick-add dialog (weekly, every 2 weeks, monthly, every 2/3/6 months, yearly), automatic or confirmed; due items shown in the Month view with Add/Skip; a start date in the past (TST-025): the saved transaction is the first occurrence, an automatic rule at once adds every later occurrence up to today (each with its own date; it also does so when it is switched to automatic or its end date changes in Settings, and at every app start for rules that fell behind), a confirmed rule lists every past occurrence in "Do potwierdzenia" / "To confirm" with its date. After Add, Quick add tells how many: a success toast "Dodano też wcześniejsze wystąpienia: N." / "Earlier occurrences added too: N." (automatic) or an info toast "Wcześniejsze wystąpienia czekają na potwierdzenie w widoku Miesiąc: N." / "Earlier occurrences wait for confirmation in the Month view: N." (confirmed); Settings shows the first toast when switching a rule to automatic (or changing its end date) adds occurrences. No toast when there is nothing earlier. The "To confirm" card shows all due items of all months, oldest first, whichever month is open in the Month view, so past items are reached from the current month; the transactions they create land in their own months; list in Settings with auto toggle, end date and delete. A recurring expense with a bill's property and category pays that bill (BBB-041, see Bills control).
- [x] Splits: "Split into lines" in the quick-add dialog, with the amount left to assign.
- [x] NBP rates: button in Accounts and rates, optional automatic fetch on start (table A, PLN base only); all table A currencies become available.
- [x] Backups: automatic once a day on start, manual backup, list, restore (current data saved first), keep 30, folder Documents/Bad Boy Budget/backups.
- [x] CSV export of transactions (per year or all), folder Documents/Bad Boy Budget/export. Format (BBB-079, both languages): UTF-8 with BOM, `,` between fields, `.` as the decimal separator with two decimals and a leading minus for expenses (`-1234.56`, `0.05`), CRLF line ends; a field with a comma, a double quote or a line break is put in double quotes and its quotes are doubled (RFC 4180). The header row stays in the profile language and the column order is unchanged (date, kind, description, account, target account, category, amount, currency, target amount, target currency, amount in base currency). A double click in Polish Excel may not split the columns (owner accepted); the Settings hint points to Data > From Text/CSV.
- [x] GitHub Actions workflow building Windows and macOS (universal) installers on a `v*` tag (not run yet; needs a push).

Milestone 3 (profiles), 2026-11-28:

- [x] Profiles (BBB-068): picker on start, first-start profile creation, add profile, switch from the sidebar, picker toggle and profile rename/avatar in Settings, existing database moved into the first profile, backups and exports per profile.
- [x] Onboarding wizard (BBB-024): base currency, first accounts with opening balances, review of default categories for every new profile; skip lands on Accounts.
- [x] Profile export, import and delete (BBB-069): `.bbb` export, import as a new profile, delete with typed-name confirmation and a kept last backup; pre-profile backups moved into the migrated profile.
- [x] Backup folder choice (BBB-029): removed in BBB-078; backups always go to the default folder, a stored custom folder is reported once and dropped.

Milestone 4 (v0.1.0), in progress:

- [x] In-app help (BBB-065): "?" button in the sidebar, What's new from the version history, 6-step tour, dot after an update.

Pending:

- [ ] CSV import from banks (on hold until the owner provides sample bank formats).
- [ ] Properties, Vehicles and Goals modules UI; leasing contracts UI; bill schedules.
- [ ] Excel import (disabled, tooltip "Do dorobienia" / "Coming soon"); requirements written 2026-11-29 (BBB-062, temporary).

## Open questions

1. Bill-schedule granularity: is monthly/bimonthly/quarterly/yearly with a due day enough, or are meter readings and settlement periods (e.g. yearly gas settlement) needed? Default for now (BBB-039): the four frequencies with a due day, no meter readings or settlement periods; a yearly settlement is an ordinary expense line. Revisit when the owner asks.
2. Which banks will CSV files come from (formats)? The owner will provide samples before the CSV import milestone.
3. Subcategories: one level or any depth? Proposal: one level.
4. Should budgets also work per subcategory or per asset?
5. Is a calendar view or a balance forecast (future recurring transactions) needed?
6. Structure of the real Excel file (later phase).
