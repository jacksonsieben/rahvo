# 01 — Domain

The nouns of Rahvo, what each one means, and the rules that hold between them.
Later specs build on these definitions; if they disagree, this document wins
until it is changed.

Two layers, kept strictly apart (VISION principles 1–3):

| Layer | What | Who writes it | Can change? |
|---|---|---|---|
| **Record** | What providers reported | Importers | Never. Insert only |
| **Interpretation** | What Rahvo and the user make of it | Matchers, rules, the user | Always. Every row can be removed or recomputed |

Everything the app shows (balances, totals, the month's cascade) is **derived**
from both layers at read time or cached as a recomputable projection. No total
is ever stored as a fact.

## Record layer

### User

Owns everything. Every table below carries `user_id`; no query crosses users.

### Connection

One authorisation with one provider.

| Field | Notes |
|---|---|
| `provider` | `enablebanking` · `trading212` · `manual` |
| `institution` | e.g. BPI, ActivoBank, Wise |
| `status` | `active` · `expiring` · `expired` · `revoked` · `error` |
| `consent_expires_at` | PSD2 consents expire (at most 180 days); see [02](02-import.md) |
| `last_synced_at` | |

Secrets (tokens, API keys) are stored encrypted, never returned by the API.

### Account

A place where money sits.

| Field | Notes |
|---|---|
| `connection_id` | Null for accounts kept by hand |
| `provider_account_id` | Stable id from the provider |
| `name` | User-editable label |
| `kind` | `checking` · `savings` · `investment` · `credit_card` ([07](07-credit-cards.md)) (later: `cash`) |
| `currency` | ISO 4217. One account, one currency: a multi-currency Wise profile is one account per currency balance |
| `iban` | When the provider gives one; used by transfer matching |
| `tracked` | Whether it counts in the month. Default true |
| `by_hand` | Whether the user keeps it by hand. Only these accounts take transactions written by hand: what a synced one has comes from its bank |

`kind` matters beyond display: **money moved into a `savings` or `investment`
account is saving**, not spending (see [04](04-month.md)). A Wise Jar, a
savings account and a Trading 212 account are all of that kind.

**External own accounts.** Sometimes money goes to an account of yours that
Rahvo does not sync (yet). The user can declare it as an account with no
connection, so transfers to it are still transfers, not expenses.

### Transaction

One movement on one account, exactly as the provider reported it.

| Field | Notes |
|---|---|
| `account_id` | |
| `provider_tx_id` | Provider's id, or a deterministic hash when it has none ([02](02-import.md)) |
| `booked_on` | Date the bank booked it. Decides which month it falls in |
| `value_on` | Value date, when given |
| `amount_minor` | Integer in minor units (cents). Negative = money out |
| `currency` | The account's currency |
| `description`, `counterparty_name`, `counterparty_iban` | As reported |
| `raw` | The provider's full payload, as JSON |
| `source` | `import` or `manual` |
| `replaces_id` | Manual only: the voided transaction this one takes the place of |

Invariants:

- **Insert only.** An `UPDATE` on an imported transaction is rejected by the
  database itself, not just by the API.
- **Idempotent import.** `(account_id, provider_tx_id)` is unique; re-syncing a
  window inserts nothing new.
- **Pending transactions** (not yet booked) are kept apart and replaced on each
  sync; only booked ones enter the record.
- **Manual transactions** are the one exception to "never edited": the user
  wrote them, so the user can edit, delete and bring them back. The rows
  themselves still don't change: deleting voids one (soft delete); editing voids
  it and writes another that replaces it, so an edited transaction has a new id;
  bringing one back writes it again, with its flow and its plan item. Following
  `replaces_id` back gives the history the app shows. A voided transaction counts
  nowhere.

## Interpretation layer

Every interpretation row carries a `source`:

| Source | Meaning | Precedence |
|---|---|---|
| `user` | Set or confirmed by the user | Highest. Never overwritten by a rule |
| `rule` | Applied by a user rule; carries `rule_id` | Removed with its rule |
| `suggestion` | Proposed by a matcher, waiting for the user | Lowest. Shown, not counted until confirmed — unless its confidence is above the auto-accept threshold |

Recomputing (after a rule changes, after new data arrives) deletes and
regenerates `rule` and `suggestion` rows. It never touches `user` rows.

### Flow

What a transaction *is*, one per transaction:

| Flow | Meaning |
|---|---|
| `income` | Money in from outside you |
| `expense` | Money out to someone else. Refunds are expenses with a positive amount and reduce spending |
| `transfer` | Between two of your accounts; neither income nor expense. One out of a `savings` or `investment` account into one that isn't for savings is **taken from savings** in the month ([04](04-month.md)) |
| `saving` | A transfer whose destination is a `savings` account or a tracked `investment` account. Derived from the accounts, not set by hand |
| `ignored` | Excluded from everything, by the user's choice |

Default when nothing else applies: negative → `expense`, positive → `income`.

### Transfer

Links the two sides of one movement between your own accounts.

| Field | Notes |
|---|---|
| `debit_tx_id` | The money-out side, or null when it came from an own account that shows no transactions |
| `credit_tx_id` | The money-in side, or null when it went to such an account, or has not arrived yet |
| `counter_account_id` | The account of the missing side: set when exactly one of the two is null |
| `said_account_id` | The other account as the user said it by hand ([03](03-transfers.md#saying-it-by-hand)), or null |
| `confidence` | 0–1, from the matcher |
| `source` | As above |

At least one side is always there. Each transaction is part of at most one
transfer. Amounts may differ when the transfer crosses currencies. How pairs are
found: [03](03-transfers.md).

### Category and category assignment

Categories are entities with stable ids; renaming one rewrites nothing. One
category per transaction, assigned with a `source`. Hierarchy (sub-categories)
is allowed one level deep.

### Rule

A user-defined condition → action, applied in order.

- **Conditions:** account, amount range, sign, description / counterparty
  contains or matches, counterparty IBAN, weekday or day-of-month window.
- **Actions:** set category, set flow, link to a plan item, pair as transfer
  with an account, mark as main income.

Every annotation a rule produces carries its `rule_id`. Deleting or editing a
rule removes its annotations and re-runs it; nothing it did survives it.

### Plan item

What you expect each month, or at another pace: every year, every few weeks,
or just once. Plan items are **entered by hand**, or added from what Rahvo
[suggests](#suggested-plan-items) from payments that repeat.

| Field | Notes |
|---|---|
| `name` | e.g. Rent, Gym, Food |
| `type` | `fixed` (an expense you commit to) · `saving` (money you commit to put aside) · `variable` (an expected envelope, e.g. Food 200) · `expected_income` |
| `amount_minor` | Expected amount |
| `matches` | Category, rule or counterparty that links actual transactions to it |
| `due_day` | Optional, for fixed and saving items that come every month: roughly when in the month |
| `repeat` | How often it comes: `monthly` (the default) · `every_months` *n* (12 is every year) · `every_weeks` *n* · `about_weeks` *n*–*m* (about every *n* to *m* weeks) · `once`. See [below](#items-that-dont-come-every-month) |
| `on` | For every `repeat` but `monthly`: the date of its next occurrence when it was written (for `about_weeks`, of the last payment; for `once`, its only date) |
| `spread` | For fixed and variable items that don't come every month: whether a part is put aside every month (`true`) or it all counts in the month it falls in |
| `account` | Saving items only, optional: the account the money goes into, one whose incoming transfers are `saving` (a `savings` account, or a tracked `investment` one). A `saving` transfer into it in the period, linked to nothing by hand, is the item's |

Plan items are **versioned by period**: a change applies from a given period
onwards, so a past month is always shown with the plan it actually had. The user
chooses between this month and the next one; the change takes the place of any
version that would begin later. Deleting an item is a version that ends it, so it
stays in the months it had. Only an item that no transaction was ever linked to
can be removed altogether, which is how adding one is undone. `type` never
changes.

**Months from before the plan.** Imported history is older than the plan: in
those months there was none to be faithful to. So an item, when it is added or
changed, can also be made to hold there, from a month the user picks.

- Only in **closed months before the first one with a plan** (a month in which
  any item was active), back to the first one with data. A month that had a plan
  is never rewritten, also when the item wasn't in it: an item added in December
  to a plan that began in November can hold up to October and from December on,
  not in November. The API refuses any other month (`not_before_plan`).
- The versions the item gets there are marked (`before_plan`). They don't make a
  month a planned one, so the next item can be taken back as far.
- What the item was in those months before is **replaced** by its new version:
  extending it from a later month than last time takes it out of the ones before
  it. Its versions from the first planned month on stay. A change that asks for
  no past month leaves the marked versions alone.
- **What the user linked by hand stays as it is.** A transaction linked to this
  item counts against it there from now on; one linked to another item, or put
  outside the plan, doesn't. The others are found by category or account, as in
  any month.
- The app says how many closed months change, and how, before saving. What it
  does to them: [04](04-month.md#an-item-in-months-before-the-plan).

#### Items that don't come every month

Designed in issue #132 ([`docs/design/recurring/`](../design/recurring/)), where
the operator took the recommended option of each decision.

An item with a `repeat` other than `monthly` has **occurrences**: dates it is
expected on, each with the item's amount. They are worked out from `repeat`,
`on` and the transactions linked to the item, never stored.

- **`every_months`** follows the calendar: `on`, then the same day every *n*
  months (the last day of the month when that day doesn't exist). An `on` before
  the period the item starts in was the last time: the first occurrence is the
  next one from that period on.
- **`every_weeks`** and **`about_weeks`** follow the payments: the next
  occurrence is *n* weeks after the last transaction linked to the item. Before
  there is one, `on` is the first occurrence of `every_weeks`, and what
  `about_weeks` counts from. For `about_weeks` it is a window, *n* to *m* weeks
  after it. A new interval still counts from the last payment, unless its `on`
  is later.
- An item in weeks that is skipped counts the next one from the day it was
  expected (the middle of its window).
- **`once`** has one occurrence, on `on`. Once it is paid, skipped or ended,
  the item has nothing more to expect and leaves the plan screen; it stays in
  the months it had, like a deleted item.
- A transaction linked to the item fills the **occurrence nearest to it**, up to
  half the interval away (for `once`, the only one), so a payment a little early
  or late is still that occurrence's and the next stays on its date.
- An occurrence not paid by its date (by the end of its window for
  `about_weeks`) stays **expected** until it is paid, skipped ("not this time")
  or its date is moved by hand. Moving the date of a calendar item moves the
  occurrences after it.
- An occurrence falls in the **period its date is in**; a window, in the period
  it starts in. A `once` item added after its date falls in the current period.

What an occurrence does to the month is in
[04](04-month.md#items-that-dont-come-every-month). `repeat`, `on` and `spread`
are versioned with the rest of the item.

#### Suggested plan items

Decision 4 of issue #132
([`suggest.html`](../design/recurring/suggest.html)). Payments that repeat and
are in no plan item are a question in Review
([03](03-transfers.md#the-review-queue)). They are found each time it is opened,
never stored. All of this must hold:

- **Same payee**: the name or the IBAN, or the same description on the same
  account when the bank names nobody, as for the [salary](04-month.md).
- **Similar amounts**: within ±25% of the newest payment. Only the newest
  payments in a row count: one of another amount ends the row, so a shop where
  everything is bought is not suggested.
- **Regular gaps**, over the newest payments that have them:
  - *on the calendar*: 3 payments around the same day every *n* months, up to 7
    days apart; or 2 a year apart, up to 21 days. Every month suggests a monthly
    item with its day;
  - *in weeks*: 3 payments, the longest gap at most 1.5 times the shortest, and
    none under 6 days. Whole weeks, to a day, are `every_weeks`; the others are
    `about_weeks`, from the shortest gap rounded down to the longest rounded up.

  When both the calendar and whole weeks fit, the one that explains more
  payments wins; on a tie, the calendar.
- **Spending** that is no instalment, in the plan's currency, and that no other
  question in Review is about.
- **Not over**: the days since the newest payment are at most 1.5 times the
  longest gap.

The amount suggested is the newest payment's. On the calendar, the next date
keeps the usual day: the domain paid on 14 March and then on 2 April is next due
on 14 March.

"Add to the plan…" opens the form filled in, and the user may change any of it
but make it a saving. Saving it also links the payments it was found in to the
item. "Not a plan item" is kept for that payee, which is not suggested again.
Both can be undone.

### Income source

A recognised payer. One of them is the **main income**: its arrival starts a
new period. Detection: [04](04-month.md).

### Period

A month in Rahvo's sense: from one main-income arrival to the day before the
next. Periods are derived from income-source detections plus any user
override of a start date; their only stored state is the **carry-over choice**
made at close ([04](04-month.md)).

## Later (modelled, not built yet)

- **Credit card**: an account of kind `credit_card`, a liability. Purchases
  are expenses on the day of purchase; the monthly settlement is a transfer
  from checking to the card. Split purchases (instalments) need their own
  model; see [07 — Credit cards](07-credit-cards.md).
- **Goal**: a target amount by a date, or a contribution per period; either
  derives the other. A goal's contribution becomes a `saving` plan item.
- **Shared finances, cash**: possible later, no date.
