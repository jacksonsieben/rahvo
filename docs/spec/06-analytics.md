# 06 — Analytics

Three questions the month screen does not answer on its own:

1. **Where did the money go?** In one period, or in several, by category.
2. **Is it changing?** This period against the ones before, overall and per
   category.
3. **Where will it land?** At the end of this period, and at the end of the
   year.

Terms come from [01 — Domain](01-domain.md). Periods are the ones of
[04 — The month](04-month.md) (from one main-income arrival to the day before
the next), never the calendar month. Categories are the ones of
[05 — Categories](05-categories.md); spec 05 is being written at the same time,
so what this document assumes about it is listed in
[What this spec assumes from 05](#what-this-spec-assumes-from-05). Where they
disagree, 05 wins until this one is changed.

Everything here is **derived** at read time from the record and the
interpretation layers (VISION principle 3). Nothing in this spec adds a stored
total, and every figure opens the transactions behind it (VISION: every number
explains itself).

## What counts

Analytics counts the same transactions as the month, with the same flows, so
that no figure in one screen disagrees with the other.

| Flow ([01](01-domain.md)) | In analytics |
|---|---|
| `expense` | **Spent**, by category. A refund is an expense with a positive amount and reduces its category |
| `income` | **Came in**, by income source (main income, other) |
| `saving` | **Kept**: shown on its own line, never as spending ([04](04-month.md), *Saving is committed, not spent*). Counted once, on the debit side's booked date ([03](03-transfers.md)) |
| `transfer` | Nowhere |
| `ignored` | Nowhere |

And, as in the month:

- Only **booked** transactions count. Pending ones are left out (they are
  replaced on every sync, [01](01-domain.md)).
- Only accounts with `tracked = true` count.
- A **voided** manual transaction counts nowhere; the one that replaced it
  counts.
- An interpretation of source `suggestion` below the auto-accept threshold does
  not count ([01](01-domain.md)): a transfer only suggested leaves both sides
  with their default flows, a category only suggested leaves the transaction
  under **No category**.
- A transaction belongs to the period that contains its `booked_on`.

The four lines of a period, used across this spec:

```
  Came in            income in the period
− Spent              expenses (net of refunds)
− Kept               saving flows
= Left               what the period added to (or took from) your tracked accounts
```

*Left* is not the month's *free now*: the cascade works with planned amounts and
carry-over, analytics only with what happened. Both are built from the same set
of transactions; a test in `rahvo-domain` checks that the month's actual lines
and analytics' *Spent* and *Kept* add up to the same amounts for the same period.

### The open period and partial periods

- The **current period** is open: its figures are *so far* and say so ("Spent
  so far, day 12 of ~31"). The expected end is the expected next start of
  [04](04-month.md).
- The **first period** of the history usually starts before the history start
  (spec 02 imports a window, not everything). It is marked **partial**, shown,
  and left out of every baseline below.
- Until a main income is confirmed, periods are calendar months
  ([04](04-month.md)); analytics follows whatever periods the month uses, and
  recomputes when they change.

## Where the money goes

For a **range of periods** (by default the current one, so far):

- **Spent**, total, then by category, largest first, each with its amount and
  its share of the total.
  - Top-level categories first; a category opens its sub-categories (one level,
    [01](01-domain.md)), then the transactions.
  - **No category** is a line like any other, never hidden, so the total always
    adds up. It opens the uncategorised transactions, which is where the user
    goes to categorise them.
  - A category whose refunds exceed its spending in the range shows a negative
    amount and sorts last.
- **Came in**, split into main income and other income.
- **Kept**, split by destination account (the savings or investment account
  the money went to).
- **Left**, as above.

A range is one period, or several consecutive ones added together (*last 3*,
*last 6*, *the year*, see [The year](#the-year)). Figures for a range are sums
of the periods in it, never averages; averages appear only as the *usual* of
[Trends](#trends).

Inside a category, the detail also shows:

- the **top counterparties** in that category for the range (by amount, top 5
  and *others*);
- the same category in the previous periods (a small series, see
  [Trends](#trends)).

A filter by **account** narrows every figure to the chosen accounts. A saving
counts when its debit side is on a chosen account.

Every figure opens the list of transactions behind it, filtered by range,
flow, category, counterparty or account as the figure was.

Plan items are not a dimension here: planned against actual belongs to the
month screen. See open decision 8.

## Trends

### Series

For the last **12 periods** (closed ones, plus the current one so far, marked
as such), per period:

- Came in, Spent, Kept, Left;
- Spent per top-level category, and per sub-category on request.

Periods are not the same length (28 to 35 days, more when a salary is late).
Series show **totals per period**, not totals per day; open decision 5.

### The usual

The **usual** for a figure is the **median of the last 6 closed periods**,
leaving out the partial first one. Median, not mean, so one exceptional period
(a holiday, a car repair) does not move it. With fewer than **3** closed
periods there is no usual, and the app says how many more it needs.

### This period against the usual

The open period is compared **at the same day**: spending from day 1 to day *n*
of this period against the median of spending from day 1 to day *n* of the last
6 closed periods (day *n* counted from each period's start). That is the
measure of the *heavier than usual* signal of [04](04-month.md), which looks at
unplanned + overrun; here it is applied to all spending and to each category.

A category is **above its usual** when its spending so far is more than
**1.5 times** its usual at the same day **and** at least **50.00** above it: the
thresholds of 04's signal, so the two never disagree on what "heavy" means.
Such categories are listed first in the trend view ("Restaurants: 180.00 so
far, usually 90.00 by now"). Categories **below** their usual are shown too,
without colour: spending less is not an alarm, nor a reward.

### History changes with interpretation

Categorising an old transaction, undoing a transfer or changing a period's start
date changes past periods, and therefore the series and the usual. That is by
design (principle 2: interpretation is reversible and everything is
recomputed). Nothing here is snapshotted.

## Projection

A projection is an **estimate**, labelled as one, with its method one tap away
("based on your plan and your usual spending after day 12"). It never becomes
a fact: when the period closes, the actual figures replace it.

### To the end of the period

```
  Spent so far                                          what is booked
+ Plan still to come                                    fixed and saving items not done yet: planned
                                                        variable items: planned − actual, at least 0
+ Usual unplanned for the rest of the period            median, over the last 6 closed periods, of
                                                        unplanned spending from day n+1 to their end
= Projected spending at close
```

and from it **projected free at close**: the month's *free now* if the rest of
the period goes as planned plus the usual unplanned. This is the figure the
phone shows ("At this pace: −40.00 at close").

- **Plan still to come** uses the plan version of the period and the rules of
  [04](04-month.md) (an item paid counts its actual, a skipped item nothing),
  so the projection never counts a plan item twice.
- **Usual unplanned** uses the same day index as [Trends](#trends), so a period
  whose unplanned spending usually piles up at its end is projected that way.
- With **fewer than 3 closed periods**, the usual unplanned falls back to the
  current period's pace: unplanned so far ÷ days elapsed × days left, labelled
  *rough*. On the first days of a period (fewer than 5 elapsed) there is no
  projection at all: too little to say anything.
- A **late salary** ([04](04-month.md)) stretches the period: days left are
  counted to the expected next start and, once it has passed, the projection
  says the date is unknown and projects to today.

Per category there is no projection; variable plan items already show how far
each envelope has gone in the month screen. See open decision 4 for a range
instead of a single figure.

### The year

**Which year** (open decision 2). *Assumed:* the year is the **12 periods named
after its months** ([04](04-month.md) names each period after the calendar
month it mostly covers; only two periods in one calendar month share a name, so
a year has 12 or, rarely, 11 or 13 periods). That keeps every figure of the year
equal to the sum of periods the user sees in the month screen. Its dates are
the start of the period named January to the end of the period named December.

**The year so far** is the sum of its closed periods plus the current one so
far: Came in, Spent, Kept, Left, and Spent by category.

**To the end of the year**, each remaining period is projected as:

| Line | Projected as |
|---|---|
| Came in | Main income: the median of its last 3 arrivals (the amount range of [04](04-month.md)). Plus `expected_income` plan items |
| Spent | Planned `fixed` and `variable` items, plus the usual unplanned per period |
| Kept | Planned `saving` items |

using the plan as it stands, including any version already set to begin in a
later period ([01](01-domain.md): plan items are versioned by period). The
current period counts its own projection to close.

The result: **projected year** (Came in, Spent, Kept, Left) and its headline,
**kept this year**: Kept plus Left, what the year adds to your tracked
accounts.

Carry-over plays no part in the year: it moves a result from one period to the
next, inside the same money.

What the year projection does not see: expenses that are neither in the plan
nor in the usual. A yearly bill (insurance, a tax) paid in one period is in no
median of 6, so it is not projected unless it is a plan item. Plan items are
per period today; see open decision 13.

## Multi-currency

Rahvo has one **display currency** per user: the one [04](04-month.md) assumes
for the cascade, the main income's currency (without one, the most common
currency among tracked accounts). Analytics uses the same.

Totals **never add amounts in different currencies** as if they were one.
Until exchange rates exist:

- transactions in other currencies are **left out** of every total, and each
  screen says so, per currency ("Also 4 transactions in BRL, 1 250.00 BRL, not
  included"), opening them;
- a saving from a EUR account to a BRL account counts in EUR, because the debit
  side is the one counted;
- a card payment in another currency on a EUR account is already in EUR (spec
  02 stores what the account was debited) and counts normally.

Once rates exist (spec 03, open decision 7, assumes ECB daily rates stored by
the server): transactions in other currencies are **converted at their booked
date's rate**, the provider's rate in `raw` first, then the ECB one, and each
converted figure is marked as such. See open decision 7.

## On the phone

Analytics is a **read** screen; the phone is where it is read most. The layout
belongs to the design issue (#47, `needs-design`); this section fixes what it
contains and in what order.

### Where it lives

The shell has five places (Month, Transactions, Review, Accounts, Settings);
analytics is not one of them. *Assumed* (open decision 1):

- the **Month** screen gains a short section under the cascade, **Where it
  went**: the 3 largest categories so far, *the rest*, and a link to the full
  analytics screen;
- the **analytics** screen opens from there (and from the sidebar on the
  desktop) and starts on the period the month screen was showing.

### What the phone shows, top to bottom

1. **Period**: the current one by default; arrows or a swipe move between
   periods; a picker chooses a range (this period, last 3, last 6, the year).
2. **Headline**: Spent so far, and the usual at this day ("612.00 · usually
   540.00 by day 12"). For a closed period: Spent, and the usual.
3. **Categories**: one row per category, largest first, with its amount and a
   bar of its share; *No category* among them; categories above their usual
   marked. Tap: sub-categories and top counterparties, then transactions.
4. **Trend**: Spent per period for the last 6 periods on the phone (12 on wider
   screens); the open period shown as *so far*. Tap a period: it becomes the
   selected one.
5. **Projection**: projected free at close for the open period; for the year,
   kept this year so far and projected.
6. **Left out**: transactions in other currencies, if any.

The charts are those of the shell design (`docs/design/shell/charts.html`):
bars, proportion, six months, month against month, each in its fixed shape and
colour. The number rules of the shell hold: a value that does not exist yet (no
usual, no projection) is a dash, never 0.00.

### Desktop

Same contents, side by side (categories next to the trend) and with one more
view: a **table of categories × periods** (12 columns), each cell opening its
transactions.

### Fast and light

At one person's volume (a few thousand transactions a year) everything is
computed on request from the transactions, in `rahvo-domain` (pure functions
over the rows the API loads), with no cache. One request per screen:

| Request | Returns |
|---|---|
| `GET /api/analytics/spending?from=<period>&to=<period>&account=<id>…` | The four lines, Spent by category and sub-category, Kept by account, left-out currencies |
| `GET /api/analytics/trends?category=<id>` | 12 periods of series, the usual, this period at the same day |
| `GET /api/analytics/projection` | Projection to close and for the year, with the method used |

Bodies typed in `api-types`. If it ever gets slow, a projection cache is allowed
by [01](01-domain.md) (recomputable, never a fact); not before it is measured.

## What this spec assumes from 05

- One category per transaction, assigned with a `source`; one level of
  sub-categories ([01](01-domain.md)).
- A transaction may have no category: it shows under **No category**.
- Categories apply to expenses. Income is split by income source, not category
  (open decision 10). A `saving` or `transfer` carries no category that counts
  here.
- A category may be deleted or merged; its past transactions then follow
  whatever 05 decides (moved to another category, or back to none), and the
  series of past periods change with it.

## Out of scope

- **Transfers**, other than `saving`, and **ignored** transactions (above).
- **Investment performance** and the value of holdings (VISION, *Not in scope*;
  M6 covers what money moved).
- **Balances and net worth over time.** Balances are derived in spec 02; a chart
  of them belongs with investments (open decision 11).
- **Budgets per category.** Envelopes are `variable` plan items, in the month.
- **Credit cards** (M5): purchases are expenses on the day of purchase
  ([01](01-domain.md)), so they will appear here without a change; instalments
  are for spec 07.
- **Export** (CSV, PDF) and shared reports.
- Tags, several categories per transaction, custom date ranges that cut a
  period in two.

## Examples

Display currency EUR. Usual = median of the last 6 closed periods.

### 1. One period, where it went

Period *December* (27 Nov – 26 Dec), closed.

| Transaction | Flow | Category | Counts as |
|---|---|---|---|
| Salary +1 800.00 | income | — | Came in, main income |
| Rent −700.00 | expense | Housing | Spent |
| Pingo Doce −62.40, −48.10, −55.00 | expense | Groceries | Spent |
| Pingo Doce refund +12.00 | expense | Groceries | Spent, reduces Groceries |
| BPI → ActivoBank −500.00 / +500.00 | transfer | — | Nowhere |
| BPI → Wise Jar −150.00 | saving | — | Kept |
| Café −3.20 | expense | none | Spent, No category |
| Wise BRL −300.00 BRL | expense | Gifts | Left out: 1 transaction in BRL |

Came in 1 800.00 · Spent 856.70 (Housing 700.00 · Groceries 153.50 · No
category 3.20) · Kept 150.00 · Left 793.30. The 500.00 between BPI and
ActivoBank appears nowhere.

### 2. A category above its usual

Day 12 of the open period. Restaurants so far: 180.00. Restaurants by day 12 in
the last 6 closed periods: 70, 85, 90, 95, 110, 60 → usual 87.50. 180.00 is more
than 1.5 × 87.50 = 131.25 and 92.50 above it → **above its usual**, listed
first. Groceries 150.00 against a usual of 120.00: 1.25 ×, not marked.

### 3. Projection to close

Day 12 of ~31. Spent so far 946.00: Rent 700.00 (paid), Food 150.00, unplanned
96.00. Plan still to come: Gym 30 not paid yet, Food 200 with 150 spent → 30 +
50 = 80. Usual unplanned from day 13 to the end: 160.00. Projected spending at
close 946 + 80 + 160 = **1 186.00**. With 1 800 in and 150 kept as planned,
Left at close ≈ 464.00; projected free at close is what the cascade would show
with those actuals.

With only 2 closed periods: unplanned so far 96.00 ÷ 12 days × 19 days left =
152.00, labelled *rough*.

### 4. The year

It is the period named *June*, day 12. Closed periods January–May: Came in
9 000, Spent 6 200, Kept 750, Left 2 050. June projected to close (example 3):
Came in 1 800, Spent 1 186, Kept 150. Remaining periods July–December, 6 of them: main
income median 1 800, plan fixed + variable 930, usual unplanned 170, saving
150 → each: in 1 800, spent 1 100, kept 150.

Projected year: Came in 9 000 + 1 800 + 10 800 = 21 600; Spent 6 200 + 1 186 +
6 600 = 13 986; Kept 750 + 150 + 900 = 1 800; Left 5 814. **Kept this year**:
1 800 + 5 814 = 7 614 (estimate).

## Open decisions

For the operator to choose. Each has the default this spec assumes.

1. **Where analytics lives.** *Assumed:* no new place; a *Where it went*
   section under the month's cascade, and a full screen opened from it (and
   from the desktop sidebar). Alternatives: a sixth place (on the phone it
   would replace one of the four in the bottom bar, or go in a menu), or a tab
   inside Month.
2. **Which year.** *Assumed:* the 12 periods named after the year's months, so
   the year equals the sum of the periods the user sees. Alternative: the
   calendar year by booked date (1 Jan – 31 Dec), which cuts the periods at
   both ends and so disagrees with the month screen there.
3. **How the rest of a period is projected.** *Assumed:* plan still to come +
   the usual unplanned from the same day to the end (median of 6); the current
   pace (*rough*) until 3 periods have closed; nothing before day 5.
   Alternatives: always the current pace, or plan only (no unplanned at all).
4. **One figure or a range.** *Assumed:* one figure, labelled as an estimate.
   Alternative: a range (e.g. between the 25th and 75th percentile of past
   unplanned spending), at the cost of a busier phone screen.
5. **Periods of different lengths.** *Assumed:* series show totals per period,
   and the open period is compared day by day. Alternative: normalise every
   period to 30 days, which makes series smoother but shows amounts that were
   never spent.
6. **The usual and "above its usual".** *Assumed:* median of the last 6 closed
   periods, at least 3 needed; above when more than 1.5 × and at least 50.00
   over, the thresholds of 04's *heavier than usual*. Alternatives: other
   numbers, or a per-user setting.
7. **Multi-currency.** *Assumed:* left out of totals with a per-currency note
   until rates exist; then converted at the booked date's rate (provider's,
   then ECB). Depends on spec 03's decision 7 and spec 04's open point.
   Alternative: one view per currency, never converted.
8. **Plan against actual in analytics.** *Assumed:* no; the month screen owns
   it. Alternative: show a variable plan item's envelope next to its category
   when the item matches exactly that category.
9. **Other dimensions.** *Assumed:* category first; top 5 counterparties inside
   a category; a filter by account. Alternatives: counterparty as a view of its
   own ("where I spend the most"), or no counterparty at all.
10. **Income.** *Assumed:* split only by income source (main income, other).
    Alternative: income categories too, if 05 gives them.
11. **Balances over time.** *Assumed:* out of this spec, with investments (M6).
    Alternative: a balance line per account here, from spec 02's derived
    balances.
12. **The partial first period.** *Assumed:* shown, marked partial, left out of
    every usual. Alternative: hidden from analytics altogether.
13. **Yearly and irregular expenses.** *Assumed:* not projected unless they are
    a plan item; the year projection says so. Alternative: plan items with a
    yearly frequency (a change to spec 01 and 04), or a "usual per year" from
    the past 12 periods per category.
14. **Where it went on the phone, how many categories.** *Assumed:* 3 plus *the
    rest* under the cascade; all on the analytics screen. Alternative: 5, or the
    proportion bar only.
