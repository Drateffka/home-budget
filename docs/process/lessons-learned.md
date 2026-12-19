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
