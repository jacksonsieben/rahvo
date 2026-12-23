# 04 — The month: what is still missing

What [04 — The month](04-month.md) asks for and `main` does not do yet, as of
commit `5ceb8a0`. One line per gap, so each can become an issue. Size: **P**
small (one file or one rule, hours), **M** medium (API and app, or a new domain
rule with tests, a day or two), **G** large (a milestone of its own or a new
model).

Most of the spec is in place: periods by the main income with suggestion,
confirmation, detection, late salary, weekend shift, naming and overrides
(`crates/domain/src/month/period.rs`, `salary.rs`); the cascade with its rules
per item type (`cascade.rs`); carry-over all / nothing / part, changeable later
(`carry.rs`, `PUT /api/periods/{day}/carry`); the three signals (`signals.rs`);
`POST /api/month/preview`; and the month screen (`app/src/screens/Month.svelte`,
`app/src/screens/month/`). The gaps are at the edges.

## Gaps

| # | Spec section | Gap | Where in the code | Size |
|---|---|---|---|---|
| 1 | The cascade › How each line is computed ("An item the user skips…reserves nothing") | Skipping a `variable` envelope does nothing: `item_line` gives every variable item the `Envelope` status before it looks at skips, and counts its full plan while the period is open. The API accepts the skip (`PUT /api/plan-items/{id}/skips/{day}` checks no type), so the envelope stays reserved. Either honour the skip for envelopes or refuse it for them | `crates/domain/src/month/cascade.rs` (`item_line`), `crates/api/src/plan.rs` (`skip`) | P |
| 2 | The cascade ("Each line opens the transactions and plan items behind it") | The Fixed, Saving and Variable lines open their plan items, but an item does not open its own payments, and the Overrun line lists items without the transactions that went over. The API sends only a count (`MonthItem.payments: u32`), not the transactions | `crates/api-types/src/month.rs` (`MonthItem`), `crates/api/src/month/view.rs` (`item`), `app/src/screens/month/ItemList.svelte`, `Detail.svelte` (overrun) | M |
| 3 | The cascade › What a change would do ("Before saving a transaction or a plan change") | The preview covers add / edit / delete of a transaction and add / change of a plan item only. Saying what a transaction is (flow), linking it to a plan item, and skipping an item are saved without showing their effect first | `crates/api-types/src/month.rs` (`Change`), `crates/api/src/month/preview.rs`, `app/src/lib/entry/desk.svelte.ts`, `app/src/screens/Month.svelte` (link sheet) | M |
| 4 | Periods › Detecting each arrival › Override ("The user can move any period's start date") | The app can only start a new period after the open one began (`StartForm` limits the date to after its start and up to today, and always sends `replaces: null`). Moving a past period's start, or moving the open one's start earlier, has no screen. The API supports it (`PUT /api/period-starts/{day}` with `replaces`) | `app/src/screens/month/StartForm.svelte`, `app/src/screens/month/Detail.svelte`, `app/src/lib/api/client.ts` (`setPeriodStart`) | M |
| 5 | Periods › Marking the main income ("The user confirms it once: this is my salary") | The salary can be confirmed only from the suggestion, which needs three monthly arrivals. With fewer, or when the suggestion picks another payer, the user cannot point at a credit and say "this is my salary". `PUT /api/main-income` already takes any credit | `app/src/screens/entry/TransactionDetail.svelte`, `app/src/screens/month/Detail.svelte` (income line) | P |
| 6 | Signals › Fixed item missing ("whose usual due day has passed") | **Done** (#60): without a `due_day`, the usual day comes from the item's past payments (`plan::usual_day`). Was: only an item with a `due_day` in its plan can be missing while the period is open; `due_day` is optional, so a fixed item without one is never flagged until the period closes. The usual day could come from its past payments | `crates/domain/src/month/plan.rs` (`due_on`), `crates/domain/src/month/cascade.rs` (status), `signals.rs` (`missing`) | M |
| 7 | The cascade › How each line is computed ("Refunds reduce the line their transaction belongs to") | A refund arrives as a credit and is `income` by default (`Flow::by_default`), so it raises Income instead of lowering the line it refunds. The app offers no way to say it is a refund: the transaction detail can only ignore a transaction, and the link sheet lists unplanned expenses only. `PUT /api/transactions/{id}/flow` accepts `expense`, and linking a credit to an item already counts it as a refund in the domain | `app/src/screens/entry/TransactionDetail.svelte`, `app/src/lib/entry/desk.svelte.ts` (`setFlow`), `app/src/screens/Month.svelte` (link sheet) | P |
| 8 | The cascade › How each line is computed ("Transfers count nowhere, except saving flows… a saving transfer linked to no item still counts on the Saving line") | **Done** (#36): the matcher finds the two sides and the month leaves them out, or counts them as saving. Asking about the unsure ones is #37. Was: nothing sets a transaction's flow to `transfer` or `saving` but the user, and the app has no control for `transfer` (see 7). So both sides of a move between own accounts count as an expense and as income, and `saving` (which the API refuses to set by hand, `flow_derived`) never happens: the "other saving" part of the Saving line stays empty. The domain already handles both; what is missing is transfer matching | [03 — Transfers](03-transfers.md) (M2); `crates/api/src/record.rs` (`settable`), `crates/domain/src/month/cascade.rs` (ready) | G |

## Not gaps of M3

- **Saving is committed, not spent**: the cascade already takes saving off the
  top; showing it as "money kept" in analytics belongs to analytics, M4 in the
  [roadmap](../ROADMAP.md).
- **Open › currencies**: the spec's interim rule is what the code does (the main
  income's currency, else the most common; the month says how many transactions
  it left out, `other_currencies`).
- **Open › surplus towards a goal**: waits for goals (ROADMAP, "Later").
- Not asked by the spec, but the API has it and the app does not: going back to
  calendar months (`DELETE /api/main-income`). Worth a line in Settings when 5
  is done.
