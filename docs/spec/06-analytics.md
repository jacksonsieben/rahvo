# 06 — Analytics

Four questions the month screen does not answer on its own:

1. **Where did the money go?** In one period, or in several, by category.
2. **Is it changing?** This period against the ones before, overall and per
   category.
3. **Where will it land?** At the end of this period, and at the end of the
   year.
4. **How much do I have, and how will it grow?** Net worth across your accounts,
   how it moved, and where it gets in months or years for a given monthly
   contribution.

Analytics is one of the app's places, next to the month, not hidden inside it
([Where it lives](#where-it-lives)).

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

- the **top counterparties** in that category for the range: who the money
  in that category went to, by amount, the 5 largest and *others* (in
  Restaurants: which restaurants; in Groceries: Pingo Doce 320.00, Lidl
  140.00…). Five is what fits on a phone without scrolling; *others* keeps the
  total whole. See open decision 9;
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

## Net worth and growth

### Net worth now and over time

**Net worth** is the sum of the balances of your accounts, at a date. Balances
are the derived ones of [02](02-import.md) (*Balances*): the latest reported
balance plus what was booked after it, and backwards from there for any
earlier date. Nothing new is stored.

- **Which accounts** (open decision 16). *Assumed:* every account with a known
  balance, tracked or not: `tracked` decides what counts in the month, not what
  you own. A declared external own account with no balance is left out and
  listed ("Caixa BR: no balance known").
- **Investment accounts** (open decision 17). Until M6 brings their value from
  the provider, an investment account counts what it is worth when its provider
  reports a balance; otherwise, the money moved into it (the sum of its saving
  transfers), labelled *at cost*. Investment performance (returns per asset,
  dividends, cost basis) stays out of this spec (VISION, *Not in scope*); only
  the account's value counts.
- **Credit cards** (M5) will be liabilities and subtract.

Shown:

- **Now**: net worth, and by account kind (checking, savings, investment).
- **Over time**: a line of net worth at the end of each period of the history,
  the open period at today; the same 12 periods as [Trends](#trends), or the
  whole history.
- **Growth per period**: the change from one period's end to the next. Until
  M6, the change is what came in minus what was spent (transfers between your
  accounts change nothing). With M6 it splits into *what you put in* and *what
  the value did*.

### Growth projection

A calculator on top of today's net worth: given a monthly contribution, how much
you have in months or years, as a chart and as values.

Inputs, each with a default the user can change:

| Input | Default |
|---|---|
| Starting amount | Net worth now (or only the accounts the user picks) |
| Contribution per month | The usual of *Kept + Left* (median of the last 6 closed periods): what you actually put aside. Open decision 18 |
| Annual return | 0 %, so nothing is promised; the user enters a rate. Open decision 19 |
| Horizon | 10 years; from 6 months to 40 years. Open decision 21 |
| Inflation | Off. Open decision 20 |

Computed month by month, the contribution at the end of each month:

```
balance(m+1) = balance(m) × (1 + annual_return)^(1/12) + contribution
```

Months here are periods: a contribution per period is a contribution per month.

Shown:

- a **chart** of the projected balance over the horizon, split into *what you
  put in* (start + contributions) and *what it earned* (the rest);
- **values** at 1, 5 and 10 years and at the horizon, each with its split;
- optionally a **target**: an amount, answered with the month it is reached
  ("200 000.00 in 11 years 4 months"), or "not within 40 years".

It is an estimate, labelled as one, computed on request and never stored as a
fact. The inputs the user changed are kept as a user setting so the next visit
starts from them (open decision 22).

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
converted figure is marked as such (decided, open decision 7).

Balances (net worth) follow the same rule: until rates exist, accounts in other
currencies are listed apart, not added; with rates, a balance is converted at
the rate of the date it is shown for.

## On the phone

Analytics is a **read** screen; the phone is where it is read most. The layout
belongs to the design issue (#47, `needs-design`); this section fixes what it
contains and in what order.

### Where it lives

**Analytics is a place of its own** (decided, open decision 1): what the money
did is close to the core of the product, so it is never hidden behind another
screen. It is reached from the navigation everywhere, like Month.

- **Desktop and tablet**: one more entry in the sidebar or rail, right after
  Month.
- **Phone**: the bottom bar has room for four places plus the gear. *Assumed*
  (open decision 15): Month, Transactions, **Analytics**, Accounts; Review
  leaves the bar and becomes a badge with its count in the top bar (and a row
  on the Month screen while something waits), since it is visited only when
  there is something to answer.
- The **Month** screen keeps a short section under the cascade, **Where it
  went**: the 3 largest categories so far, *the rest*, and a link to Analytics
  on the same period (open decision 14).

The Analytics place has two views: **Spending** (where it went, trends,
projection) and **Net worth** (now, over time, growth projection).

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

And on the **Net worth** view:

1. **Net worth now**, by account kind.
2. **Over time**: the line of the last 12 period ends (or all).
3. **Growth projection**: the inputs (contribution, return, horizon) as fields
   with their defaults, the chart below them, then the values at 1, 5, 10 years
   and the horizon. Changing a field redraws at once, without a request
   (the formula runs in the app; the defaults come from the API).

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
| `GET /api/analytics/net-worth` | Net worth now by account and kind, the series of period ends, accounts left out, and the defaults of the growth projection |
| `PUT /api/analytics/growth-settings` | The user's growth-projection inputs (open decision 22) |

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
- **Investment performance**: returns per asset, dividends, cost basis (VISION,
  *Not in scope*). The value of an investment account counts in net worth;
  how each holding did does not. M6 brings the values from Trading 212.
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

### 5. Growth projection

Net worth now 18 000.00. Usual Kept + Left: 650.00 per period. The user enters
an annual return of 4 %, horizon 10 years. Each month: balance × 1.04^(1/12)
(≈ 1.00327) + 650.

After 10 years (120 months): about **122 000**, of which 96 000 put in
(18 000 + 120 × 650) and about 26 000 earned. With the default 0 %: exactly
96 000.00. Target 50 000.00 at 4 %: reached in month 43 (3 years 7 months).

## Open decisions

Decided on the PR are kept here, marked, so the numbers stay those of the
discussion. The rest is for the operator to choose; each has the default this
spec assumes.

1. **Where analytics lives.** **Decided:** a place of its own, reachable from
   everywhere. How the phone's bottom bar makes room is decision 15.
2. **Which year.** The Spending view shows "the year so far" and "projected to
   the end of the year" ([The year](#the-year)). The question is what *year*
   means there, because Rahvo's months are periods that start on salary day:
   *Assumed:* the 12 periods named January to December (the year starts on the
   salary day of late December or early January), so the year is exactly the
   sum of the months the user sees in the month screen. Alternative: the
   calendar year, 1 January to 31 December by booked date, which splits the
   first and last periods in two and so disagrees with the month screen at both
   ends.
3. **How the rest of a period is projected.** **Decided** as assumed: plan still
   to come + the usual unplanned from the same day to the end (median of 6); the
   current pace (*rough*) until 3 periods have closed; nothing before day 5.
4. **One figure or a range, on screen.** Where it shows: the projection block of
   the Spending view ("At this pace: −40.00 at close") and the year's "kept this
   year". *Assumed:* one figure, labelled as an estimate. Alternative: a range
   ("between −90.00 and +10.00 at close", from the 25th and 75th percentile of
   past unplanned spending), which is honest about the uncertainty but makes the
   screen busier. It is a spec question (what the API computes) and then a
   design one (how #47 draws it).
5. **Periods of different lengths.** **Decided** as assumed: totals per period,
   the open period compared day by day.
6. **The usual and "above its usual".** **Decided** as assumed: median of the
   last 6 closed periods, at least 3; more than 1.5 × and at least 50.00 over.
7. **Multi-currency.** **Decided** as assumed: left out with a per-currency note
   until rates exist, then converted at the booked date's rate. The tasks that
   make rates exist are the chief's.
8. **Plan against actual in analytics.** **Decided** as assumed: no; the month
   screen owns it.
9. **Other dimensions.** The *top 5* is inside a category's detail: the 5
   counterparties (shops, payees) that received the most in that category, and
   *others* for the rest ([Where the money goes](#where-the-money-goes)). It
   has nothing to do with investments. *Assumed:* category first; top 5
   counterparties inside a category; a filter by account. Alternatives: also a
   counterparty view of its own ("where I spend the most", across categories),
   or no counterparties at all.
10. **Income.** **Decided** as assumed: split only by income source.
11. **Balances over time.** **Decided:** in this spec, as net worth now, over
    time and a growth projection ([Net worth and growth](#net-worth-and-growth)).
    Its own questions are 16 to 22.
12. **The partial first period.** **Decided** as assumed: shown, marked
    partial, left out of every usual.
13. **Yearly and irregular expenses.** **Decided** as assumed: not projected
    unless they are a plan item; the year projection says so.
14. **Where it went on the Month screen.** **Decided** as assumed: 3 plus *the
    rest*, now as a shortcut into the Analytics place.
15. **The phone's bottom bar.** *Assumed:* Month, Transactions, Analytics,
    Accounts; Review becomes a badge in the top bar and a row on Month while
    something waits. Alternatives: five places in the bar (tighter targets on a
    small phone), or Accounts moves under Settings and Review stays.
16. **Which accounts count in net worth.** *Assumed:* every account with a known
    balance, tracked or not; external own accounts without one are listed apart.
    Alternatives: only tracked accounts, or a per-account switch "counts in net
    worth".
17. **Investment accounts before M6.** *Assumed:* the provider's balance when
    there is one, otherwise the money moved in, labelled *at cost*.
    Alternatives: left out until M6, or a value the user types now and then.
18. **Default monthly contribution.** *Assumed:* the usual Kept + Left (what you
    actually put aside). Alternatives: only the planned `saving` items, or
    nothing until the user types one.
19. **Annual return.** *Assumed:* one rate for the whole projection, 0 % by
    default, typed by the user. Alternatives: a rate per account kind (savings
    and investment apart, checking 0 %), or presets (0 %, 2 %, 5 %, 7 %).
20. **Inflation.** *Assumed:* off; a switch shows values in today's money at a
    rate the user types. Alternative: on by default at 2 % (the ECB target).
21. **Horizon and target.** *Assumed:* 10 years by default, 6 months to 40
    years; an optional target amount answered with the month it is reached.
    Alternative: no target.
22. **Keeping the inputs.** *Assumed:* the inputs the user changed are saved as
    a user setting (one row per user, not a total). Alternative: always start
    from the defaults.
