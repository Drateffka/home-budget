# Agent roles and workflow

- **Last change:** 2026-11-30
- **Applies to:** all AI agents working on this repository. Read together with the project `CLAUDE.md` and `docs/backlog.md`.

## Roles

| Role | Who | Responsible for | Must not |
|---|---|---|---|
| Owner | the human owner | priorities, acceptance, manual tests, permission to push | - |
| Tester | session "tester", also the supervisor | order and scope of batches, decisions left open by the spec, retests, test plan, bug reports (`TST-NNN`), contact with the owner about the round | fix product code; build or run end-to-end tests while the developer session does |
| Mother process | session "developer" | splitting work into tickets, briefing subagents, reviewing results, updating `docs/backlog.md` and the board, committing per ticket | write feature code itself when a subagent can do it; push |
| Developer | subagent, one per ticket (`BBB-NNN`) or bug (`TST-NNN`) | implementation, unit tests (`cargo test`), type check (`npm run check`), updating specs/ADRs/i18n for the change | write the end-to-end tests for its own ticket; commit or push |
| Test writer | subagent, always a different agent than the developer of the ticket | end-to-end tests for the ticket | read the implementation first (see below) |
| Analyst | session "analyst", used by the owner | requirements and analyses | get tasks from other sessions |

## Lifecycle of a ticket

1. **Brief.** The mother process sets the ticket to "In progress" in `docs/backlog.md` and briefs a developer subagent with the ticket key, its "Done when", the relevant specs and ADRs, and the files in scope.
2. **Develop.** The developer implements the ticket with unit tests, Polish and English strings, and spec updates. Done means `cargo test` and `npm run check` pass. The developer reports back: changed files, what was tested, open questions.
3. **Write end-to-end tests.** The mother process briefs a different subagent, the test writer, with the same ticket key and "Done when", plus the user-facing documentation (backlog, `docs/spec/features.md`, ADRs, version history). The test writer:
   - derives test cases from the documentation first: acceptance criteria, specified behaviour, edge cases named in the spec;
   - reads the code only second, and only to find selectors, wire the test, or understand a failure. The code must not decide what is "correct";
   - follows the conventions and tooling the tester set up in `docs/testing/` (test plan, Playwright setup in `e2e/`);
   - reports any mismatch between documentation and behaviour as a finding instead of adjusting the test to the code;
   - keeps the suite small (owner's rule, 2026-11-29): end-to-end tests cover important user flows and money or data correctness, not every small detail. Logic already covered by a Rust unit test is not repeated through the UI. A bug fix (`TST-NNN`) gets no permanent end-to-end test of its own: a temporary test may help while fixing, but it is removed once the tester accepts the fix (the Rust unit test, if any, stays).
4. **Run and fix.** Work in batches (owner's rule, 2026-11-29): the mother process groups similar bugs and features (same screen or area) into a batch. During a batch each ticket is checked with `npm run check` and `cargo test` only; the related end-to-end specs run once, after the whole batch, and the tester retests the batch as one. Never run end-to-end tests after a single small bug. Scope of the run (owner's standing rule, 2026-11-28): run only the end-to-end specs related to the batch, plus `npm run check` and `cargo test`; run the full end-to-end suite only at the end of a phase. After a low-memory kill, wait and rerun only the specs that failed or did not finish. Only one session builds or runs end-to-end tests at a time, one spec per command. Between "E2E done" and "retest done" the developer session changes app code only: no `build:e2e`, no end-to-end runs, no edits under `e2e/`. The "E2E done" handover to the tester lists the tests that were run. If an end-to-end test fails, the mother process decides whether the cause is a code bug (back to a developer) or a documentation gap (fix the docs, confirm with the owner when the behaviour itself is in question).
5. **Commit.** The mother process commits per ticket, staging explicit paths (never `git add -A`). Commit messages follow `feat(BBB-NNN): ...` or `fix(TST-NNN): ...`. It sets the ticket to "In test" and regenerates the board with `python -I scripts/backlog_board.py`.
6. **Accept.** The tester retests the batch. A bug that passes becomes "Done"; a feature becomes "Done" after the owner's manual test. Bugs found get new `TST` keys.
7. **Merge.** Each new phase is built on its own branch, not on `main` (phase 9: `feature/imports`). After the owner accepts it, the branch is squash-merged into `main`. The merge and every push need the owner's explicit approval.

## Rules for every agent

- English for code, files and docs. UI strings in Polish and English. No code comments, no emojis. The tracked Polish texts are the UI strings, `docs/version-history.txt`, the Polish part of `README.md` and the owner-facing release texts in `docs/release/`.
- Keep it simple: no new dependencies, abstraction layers or configuration "for later" without a reason stated in the report.
- Never push. Only the mother process commits, and only with the owner's standing permission (per-ticket commits).
- Do not edit `docs/testing/`: it belongs to the tester. The only exception is the test writer, who updates the matching parts of the test plan when briefed. Everyone can read it.
- Do not edit files outside the brief's scope. If something outside the scope must change, report it instead.
- Several agents may work in the repository at the same time. Before editing a file that is not in your brief, check `git status` and report conflicts instead of overwriting.
- The repository is public: no personal or family details, real files or real bank data in tracked files or commit messages. Test data is invented. Never use `git add -f`.
- When the owner is away, take reasonable decisions within the spec, record them in `docs/log.md` and go on. A question that only the owner can answer goes to "Open questions for the owner" in the backlog, and only that ticket waits. Being away changes nothing about approvals for pushing, merging or releasing.
- Never use the owner's real data: tests and manual checks use an isolated data folder (see `docs/testing/`).

## Brief template (mother process to subagent)

```
Role: developer | test writer
Ticket: BBB-NNN <title>
Done when: <copied from docs/backlog.md>
Read first: CLAUDE.md, docs/process/agents.md, <specs/ADRs>
Files in scope: <paths>
Out of scope: <paths or topics>
Report back: changed files, tests run and results, open questions
```
