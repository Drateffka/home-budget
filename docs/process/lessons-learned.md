# Lessons learned

Notes collected during the work on Bad Boy Budget, for the final review at the end of the project and for future apps built with agents.

## Product

- 2026-12-05: in-app updates matter. The updater (BBB-116) came only in 0.2.2; until then every version had to be downloaded and installed by hand, which is hard for a non-technical user. The owner wants in-app updates in every desktop app from the first public version, with a manual "check for updates" in Settings for anyone who postponed an update. Agents should suggest this when planning the first release.

## Process: phase 6 (vehicles, 0.3.0)

What worked:

- 2026-12-12: work continued while the owner was away. The analysis, all mockups and the backend were done first, and every owner question was collected in one numbered list. The owner answered everything in one message, and her changes to the mockups were small.
- 2026-12-12: the tester reviewed the mockups before the UI was built, and the owner approved them before the UI was built too. The UI was then built in small steps, one commit each.
- 2026-12-12: one E2E run per batch, plus a short temporary spec by the tester at the owner's two window sizes. Its screenshots found three bugs the permanent specs missed, one of them present since the first dashboard.
- 2026-12-12: the owner tested a build in a separate test app before the release, and that found real gaps. The release itself went through in one pass, including the in-app updater.

What went wrong:

- 2026-12-12: an owner answer was recorded in the analysis but never built: the odometer in the add vehicle dialog. The mockups didn't have the field, and the review compared the UI with the mockups, not with the owner's answers. The tester's manual checklist then asked the owner to use that missing field. Lesson: before a batch goes to the owner, trace every owner answer to a screen or a test, and write the manual checklist from the built app.
- 2026-12-12: an ambiguous answer was interpreted without asking: the reminder badge got an "OK, I see" button. The owner caught it. Lesson: when an answer can be read two ways, show the reading in the summary for the owner in plain words, not only in the docs.
- 2026-12-12: empty and new-data cases were not thought through. A vehicle added today offered a year without any data. Lesson: review every screen with a brand-new record, not only with demo data.
- 2026-12-12: the owner had to repeat a preference: fewer hint texts in the UI. Lesson: once a preference is stated, record it as a standing rule and apply it at mockup review.
- 2026-12-12: low memory stopped builds and E2E runs several times. Waiting and rerunning only what failed worked. A leftover build folder of 20 GB sat in scratch space until the end of the phase. Lesson: clean up build and scratch folders when their bug is closed.
- 2026-12-12: the agents could not list the assets of a GitHub draft without the owner's login, so the owner checked them by hand. That's acceptable, but say it up front in the release checklist.

## Process: phase 7 (loans, investments and net worth, 0.4.0)

What worked:

- 2026-12-19: the mockup review caught wording problems before anything was built: a calque ("spisz pożyczkę", now "Umorzenie") and gendered labels. Asking the owner what a word means to her was quicker than guessing.
- 2026-12-19: in retests the tester worked out the money figures by hand first (net worth, invested amount, gain %) and compared them with the screens and the export. This found a logic bug that the unit tests had missed: a buy on the same day as a valuation was left out of the value (TST-081).
- 2026-12-19: the owner's test app ran the release exe on its own data folder, with updates turned off. She tested two release candidates, and her real data was never touched.
- 2026-12-19: the owner chose the fewer-texts sweep from one short list: A remove, B move behind a "?", C keep. It was built as one batch with one shared component and checked once at both window sizes before the release.

What went wrong:

- 2026-12-19: the fewer-texts rule from phase 6 was applied to new mockups only. Old screens kept their hint lines until the owner pointed them out during the release test. Lesson: when a standing UI rule is set, sweep the existing screens once as well.
- 2026-12-19: new kinds of entries without category lines (a property sale, a property purchase, a loan forgiveness) leaked into the Excel export and the kind filters (TST-078, TST-080). Lesson: when adding a new kind of booking, list every place that sums or filters transactions (KPIs, budget, summary, export, filters, chips) and check each one.
- 2026-12-19: new-data and date cases were missed again. Net worth was hidden until the first transaction (TST-082), and a card showed a date in the future (TST-083). The phase 6 lesson held: check every screen with a brand-new profile and with the current period.
- 2026-12-19: the new "?" tip was checked with the mouse only. With the keyboard it closed itself whenever focus scrolled the page (TST-084). Lesson: test a new shared control with the keyboard, starting at the top of a long page and inside a dialog that scrolls.
- 2026-12-19: the tester's temporary spec kept the debug exe locked and blocked the developer's build. Low memory also killed release builds twice. Lesson: agree on who uses the debug exe ("exe free"), and stop leftover build processes before rebuilding.

## Process: quick fixes after phase 7 (0.4.1 and 0.4.2)

What worked:

- 2026-12-21: small owner requests were collected on one fix branch and released together after her test in the test app, instead of one release per request.
- 2026-12-21: for layout requests (summary blocks, accordion sections) the mockups were shown inside the real app at both window sizes, so the owner chose from real screens.
- 2026-12-21: a reported bug (loan forgiveness "not saved") was reproduced first on a fresh profile. It worked there, so no ticket was opened until the owner checks her own data.

What went wrong:

- 2026-12-21: a regression in quick add (suggestions that did not close, TST-085) reached the owner in 0.4.0. Lesson: test text fields with suggestions by clicking elsewhere and with Tab and Esc, not only by picking a suggestion.
- 2026-12-21: a top bar fix shortened ordinary amounts at the smaller window size (TST-087). Lesson: when a layout fix changes how amounts are shown, check typical amounts at both window sizes, not only the extreme case.

## Process: phase 12 (trips, 0.5.0)

What worked:

- 2026-12-22: two big topics came in at once (trips to build, shared-profile sync to think through). Both got a written analysis with options, the tester's review and one list of owner questions split into decisions and defaults. The owner answered in the files, which kept every answer next to its question.
- 2026-12-22: the tester checked the money figures of every batch by hand on a brand-new profile with its own scenario (three people, a split dinner, partial and over-repayments, a refund above the purchase), not only the developer's test data. All figures matched.
- 2026-12-22: small owner requests that arrived mid-phase (vehicle chart, collapsible capex) became their own tickets, with a mockup only where there was a real choice to make.

What went wrong:

- 2026-12-22: a wording bug reached the owner's manual test: the repayment switch said "Na konto" also when the user pays (TST-089). The mockup showed only the incoming case. Lesson: for a two-way action, mock up and test both directions.
- 2026-12-22: the real-data guard in E2E tripped while the owner's installed app was open. It was not our runs, but it blocked clean runs. Lesson: ask the owner to close the installed app before the end-of-phase full suite.
- 2026-12-22: the tester's temporary specs hung twice on its own locators (a closed dialog, a collapsed section after navigation) and cost a 5-minute timeout each time. Lesson: never call innerText on a locator that may be gone; re-open collapsed sections after navigation; give temporary specs a short timeout.
