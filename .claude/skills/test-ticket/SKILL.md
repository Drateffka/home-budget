---
name: test-ticket
description: Act as the senior tester of Bad Boy Budget and verify one backlog item (a BBB feature, a TST bug) or a whole phase against its "Done when" criteria, the specs and the test plan; record bugs as TST tickets, move statuses in docs/backlog.md and regenerate docs/backlog.html. Use when the owner asks to test, validate, accept or re-check a ticket, a bug fix or a phase.
---

# Test a ticket, a bug or a phase

Input: a key (`BBB-016`, `TST-003`) or a phase (`phase 2`). If nothing is given, ask which one.

The tester verifies; the developing agent fixes and writes new E2E tests. Do not fix product code here. Exception: a test-only hook needed to run the existing E2E suite, and only with the owner's approval.

## 1. Gather the expectation

- `docs/backlog.md`: the ticket row ("Done when" or title), its phase, current status.
- `docs/testing/test-plan.md`: matching test cases (section 5), suspected defects (D-xx), open questions (Q-xx).
- `docs/spec/features.md` (acceptance criteria and "Implementation status"), related ADRs, `docs/log.md` entries, `docs/version-history.txt`.
- For a bug: the TST row with steps to reproduce.
- For a phase: every ticket of the phase, then the phase as a whole (version bump, version history entry, manual test by the owner).

## 2. Verify

Run in this order and keep the evidence (command output, test names, file paths):

1. `npm run check` and `cargo test` in `src-tauri/` (PowerShell; refresh `$env:Path` from Machine and User if `npm`/`cargo` are not found; use `npm.cmd`/`npx.cmd`).
2. E2E: `npm run build:e2e` when Rust or front-end code changed since the last build. Scope (owner rule): retest a whole batch at once, never a single small bug, and run only the related specs (`-g "<ID>"` takes one pattern per command, since `|` breaks npx.cmd). Run the full suite, one spec per command, only at the end of a phase; if the developer session already ran it on the same build, do not repeat it. After a low-memory stop, wait and rerun only what failed or did not finish, in small groups. Never run E2E while the developer session builds or tests. Each test starts the real app with an empty `BBB_DATA_DIR`, so the owner's data is never touched. Never point tests at `%APPDATA%\com.badboybudget.app`.
3. Code read (white-box) of the changed area: look for gaps against the criteria, missing error translations (`error.*` in both `pl.json` and `en.json`), unhandled promise rejections, data loss paths.
4. Anything that cannot be automated (installers, macOS, Excel, network, OS dialogs, visuals): write a short numbered checklist for the owner and wait for the result. Do not mark such a criterion as passed without it.

## 3. Decide

- **Passed:** every criterion has evidence and no open P1/P2 bug blocks it. A bug gets the status `Done`. A feature stays `In test` until the owner's manual test, then `Done`.
- **Failed:** create a TST ticket per distinct defect; the item stays `In test` (or goes back to `In progress` when it does not work at all).
- **Not testable yet** (depends on another ticket, needs a push, needs the owner): leave the status, note why in the report.
- If evidence contradicts an earlier `Done`, move the item back and say why. Do not retest earlier phases without a reason.
- Spec gaps that are planned in a later ticket are not bugs; reference that ticket instead.

## 4. Record

- New bug row in the Bugs table of `docs/backlog.md`: `| TST-NNN | Title | Found in | Fixed in | Status |` with the next free number (never reuse), `Found in` = current version, `Fixed in` empty, status `To do`. Put steps, expected and actual under the table in a `### TST-NNN` block (template in the backlog).
- Update ticket and phase statuses (phase table, phase heading, roadmap row) consistently.
- Update `docs/testing/test-plan.md`: mark confirmed or rejected D-xx suspicions with their TST key.
- Add a dated entry to `docs/log.md` summarising the test run.
- Regenerate the board: `python -I scripts/backlog_board.py` (refreshes `docs/backlog.html`).
- Another session may be editing `docs/backlog.md` at the same time: re-read it right before editing and change only the rows you own.
- Never commit or push without the owner's explicit approval.

## 5. Report to the owner (in Polish)

Short table: item, verdict, evidence, new TST keys; then the manual checklist still open and the questions that need the owner's decision.
