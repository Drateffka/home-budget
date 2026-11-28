# ADR-0009: Savings as an outcome, plus goals

- **Date:** 2026-11-27
- **Status:** Accepted (2026-11-27)

## Context

In Excel, "savings" was the sum of transfers marked Saving. This measures movements, not results. Withdrawing holiday money looked like negative saving, and moving money back and forth could inflate the figure. A savings measure should not be something you can game for the statistics.

## Decision

- **Monthly result** = income - operating expenses.
- **Cash flow** = monthly result - capital expenses (ADR-0006).
- **Savings rate** = cash flow / income (empty when income = 0).
- Moving money to a savings account is a neutral transfer and does not change any of these figures. Spending the holiday money later is an expense in the month it happens.
- **Intent is tracked with goals:** `goals` (name, target amount, optional target date, optional linked account) and `goal_allocations` (dated amounts earmarked for or released from a goal).
  - Progress = sum of allocations.
  - An expense line can be marked "paid from goal", which releases the same amount from the goal.
- The budget item "save X per month" becomes a planned goal contribution.

## Consequences

- The KPI bar and Dashboard show result, cash flow and savings rate, all based on real income and expenses.
- Goals show intent and progress without distorting income, expenses or net worth.
- The budget's "left to allocate" = planned income - planned expenses - planned goal contributions.

## Alternatives

- Keep "Saving" transfers as the savings measure (Excel behaviour): open to gaming and negative-saving confusion. Rejected.
- Goals measured by a linked account balance only: simple, but one account usually holds several goals. Kept as an option (a goal may link to an account), with allocations as the main mechanism.

## Amendments (2026-11-27)

- **Goals are optional.** With no goals defined, nothing about goals is shown, and the dashboard still shows the savings rate automatically ([ADR-0014](ADR-0014-simple-by-default.md)).
- The budget has no mandatory savings or investment rows. Planned goal contributions appear only when goals exist.
