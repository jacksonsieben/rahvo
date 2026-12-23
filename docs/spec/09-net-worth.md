# 09 — Net worth

How much you have, how it changed and why, and where it gets if you keep
putting money aside. Everything about net worth is decided here; specs
[06](06-analytics.md) and [08](08-investments.md) only point to this one.

Terms come from [01 — Domain](01-domain.md), balances from
[02](02-import.md), transfers from [03](03-transfers.md), periods from
[04](04-month.md), cards from [07](07-credit-cards.md), and the value and
growth of an investment account from [08](08-investments.md).

## Summary

- **Net worth** is the sum of the balances of your accounts on a date, minus
  what you owe on cards. It is derived when asked for, never stored.
- **Every account with a known balance counts**, tracked or not. Any account
  can be excluded.
- **Over time**: one value per day, with the end of each period marked.
- **Why it changed**: what you *saved*, what your *investments did*, and, when
  there is any, exchange rates and the rest. The lines always add up to the
  change.
- **Projection**: from today's net worth and a monthly contribution, a chart
  and values over months and years. Any input can be changed on the spot.
- **In the app**: a view of Analytics, and one figure on top of Accounts.

Nine choices are [open](#open-decisions). The text follows the recommended
option of each, marked *(open N)*.

## What counts

| What | Counts as | Until it exists |
|---|---|---|
| Checking and savings accounts | Their derived balance (spec 02); an overdraft subtracts | |
| Accounts kept by hand | The balance you declared, plus what was booked after it | With no balance: left out and listed |
| Investment accounts | The value the provider reports (`total` snapshot, spec 08), so dividends, interest and cash inside are in it | Without a reported value: the money moved in, labelled *at cost* |
| Credit cards *(open 2)* | What you owe, subtracted: the card's balance, plus instalments still to be billed | Nothing until M5 |

- **Only booked transactions.** Pending ones are left out, as everywhere.
- **`tracked` plays no part.** It decides what counts in the month, not what
  you own.
- **Excluding an account.** Each account has a switch, *counts in net worth*,
  on by default. Off, the account leaves the whole line, past included, so
  switching never creates a jump. Excluded accounts are listed below the
  total with their balance ("Not counted: Joint account, 1 200.00").
- **House, car, loans**: not in this version *(open 8)*.

### Credit cards and instalments

A purchase is owed from the day it is made, so net worth drops that day.
Paying the statement changes nothing: checking goes down and the debt with it.

For a purchase in instalments, **the whole purchase is owed from the first
day**, although the month spreads it over its instalments (spec 07). The month
answers "what can I spend"; net worth answers "what is mine". Banks book
instalments in two ways (spec 07, shapes A and B), and this rule gives the
same figure for both:

- one line per instalment (A): the card's balance has only the instalments
  billed so far, so the ones still to come are subtracted on top;
- one line for the whole purchase (B): the balance already has it all.

A card with no account in Rahvo owes nothing here: its payments are expenses
on the day they leave checking.

## Net worth on a day

For each account that counts, the balance at the end of day *d* is:

1. the last anchor balance dated on or before *d* (reported by the bank,
   declared by you, or an investment `total` snapshot), plus what was booked
   after it up to *d*. An investment value is taken as it is, with nothing
   added;
2. with no balance on or before *d*, the first later one, minus what was
   booked in between, back to the account's history start.

Spec 02 derives past balances backwards from the *latest* one. Using the
nearest earlier one keeps a past day equal to what the bank said then, and
keeps a balance typed by hand in June from rewriting January.

### Money on its way

A transfer can leave one account on Friday and reach the other on Monday. In
between it is in neither balance, and net worth would dip and recover. So when
both accounts count, a transfer that is paired or *in transit* (spec 03) adds
its amount from the debit's day until the credit's. It shows as its own line,
"On its way: 500.00". Once the review queue asks "arrival not seen", it stops
being added until you answer.

A transfer to an account kept by hand never has a credit side. It counts as
arrived: it adds to that account's balance when dated after its last declared
balance.

### Days with less information

- **An account whose history starts later.** Its earlier balance is unknown,
  not zero. The line is solid from the first day on which every account has a
  balance; before that it is dimmed and names what is missing ("without
  ActivoBank") *(open 4)*. An account whose balance was zero before its first
  transaction counts as zero, so opening a new account breaks nothing.
- **Investments before Rahvo knew their value.** Trading 212 gives past
  deposits but not past values. Before the first snapshot the account counts
  *at cost*: deposits minus withdrawals, never below zero. That stretch is
  dashed *(open 3)*.
- **A connection that stopped.** The last known balance keeps counting, and
  the app says how old it is once it is more than 3 days old ("Trading 212:
  value of 3 Nov"). Nothing is interpolated; the change appears on the day
  the next value arrives.

### Other currencies

Net worth is in the display currency of [06](06-analytics.md): the main
income's. Amounts in different currencies are never added as they are.

- **Until there are exchange rates** (#72): accounts in other currencies are
  left out and listed ("Not included: Wise BRL, 1 250.00 BRL").
- **With rates**: each day uses that day's rate, or the last one published
  before it *(open 5)*. Where the rates come from is decided in #72.

## Over time

- One value per day, computed on request. Investment snapshots are kept at
  least one a day (spec 08), so the data is there.
- Ranges: last 3 periods, **last 12** (default), everything.
- The end of each period is a marked point, and today is the last one. Tapping
  a point shows net worth by account on that day.
- Below the chart, each period with its closing net worth and its change. The
  open period is *so far*.

## Why it changed

The change over a period (or any range of periods) is split into lines that
add up to it exactly:

```
  Net worth on 26 Nov                 17 640.00
+ Saved                                 +683.30    came in − spent
+ Investments                           +200.00    what the value did
    of which dividends and interest      +14.20
    of which fees                          0.00
    of which price and currency         +185.80
= Net worth on 26 Dec                 18 523.30    +883.30
```

**Saved** is what you put in: income minus expenses on the accounts that
count, investment accounts apart. When every account is tracked and counts, it
equals *Kept + Left* of spec 06. Moving money between your accounts, a deposit
to Trading 212 included, is not in it: it changes no total. Interest a bank
pays on a savings account is income in the month, so it is here too.

**Investments** is the growth of spec 08 at the end of the period minus the
growth at its start, over all investment accounts: the change in value minus
the money moved in.

The other lines appear only when they are not zero:

| Line | What it is |
|---|---|
| Instalments to come | A split purchase: minus what is not billed yet when you buy, plus each instalment as it is billed (and counted in Saved) |
| Exchange rates | Balances in other currencies revalued, and what a conversion between your accounts cost |
| Accounts that joined | An account whose history starts inside the period, at its first known balance |
| Growth from before Rahvo | The step from *at cost* to the first reported value of an investment account |
| Moved to accounts not counted | Transfers to or from an excluded account, or one with no balance |
| Ignored transactions | Flow `ignored`: they count nowhere else, but the money did move |
| Not explained | What the bank reports that the transactions do not add up to (spec 02's check), or a balance you declared again by hand |

- A deposit not yet paired with its bank side is an expense on one side and
  income on the other, both in Saved. They cancel out, so an unanswered
  transfer never distorts the total.
- Every line opens what is behind it: transactions, snapshots or accounts.
- Changes are amounts, with no percentage *(open 6)*. A percentage would mix
  the money you put in with what it earned and read like a return, which
  VISION leaves out.

## Projection

"If I keep putting this much aside, how much will I have?" A calculator on top
of today's net worth. It is an estimate, labelled as one, and never stored.

| Input | Starts as | Kept for the next visit |
|---|---|---|
| Starting amount | Net worth now, or only the accounts you pick | No |
| Contribution per month | What you usually save: the median of *Saved* over the last 6 closed periods *(open 7)* | **No**: editing it is a simulation |
| Annual return | 0 % (from −20 % to 30 %) | Yes |
| Horizon | 10 years (from 6 months to 40 years) | Yes |
| Inflation | Off | Yes |
| Target | None | Yes |

With fewer than 3 closed periods there is no usual: the contribution starts
empty and the projection waits for a number.

Month by month, the contribution arriving at the end of each:

```
balance(m+1) = balance(m) × (1 + annual return)^(1/12) + contribution
```

- One period counts as one month.
- The return applies to the whole starting amount, checking accounts
  included. To project only investments, pick only those accounts.
- With inflation on, every figure is divided by (1 + inflation)^(m/12): what
  the money would buy today. The contribution itself does not rise.
- The contribution can be negative (you spend more than comes in, or want to
  see how long savings last). The projection stops at zero and says when:
  "runs out in 2 years".

### What it shows

- A **chart** from today to the horizon, split into *what you put in*
  (starting amount and contributions) and *what it earned*.
- **Values**: every month for a horizon of up to 2 years; beyond that, 6
  months, then every year. Each with its split.
- With a **target**: the month it is reached, or "not within 40 years".

### Simulating

Changing any input redraws at once. While the contribution differs from the
usual, the usual one stays on the chart as a thin line, and the difference at
the horizon is written out ("+30 000.00 against your usual 650.00"). *Back to
my usual* undoes it. Nothing about the plan, the month or any account changes.

## In the app

*(open 1)* Net worth is the second view of the **Analytics** place, next to
Spending. The phone's bottom bar keeps the four places of spec 06. **Accounts**
shows the net worth figure on top of the list; tapping it opens this view. The
Month screen does not show it.

Top to bottom on the phone:

1. **Net worth now**, and the change in this period so far.
2. **Over time**: the line, with its range.
3. **Why it changed**: the lines above, for the chosen period.
4. **What it is made of**: accounts by kind, cards as negative, then what is
   not counted and why.
5. **Projection**: the inputs, the chart, the values.

Desktop has the same, with composition beside the line. The layout belongs to
a design issue (`needs-design`). A figure that does not exist yet is a dash,
never 0.00.

## Data and API

- `accounts.counts_in_net_worth boolean NOT NULL DEFAULT true`: set by the
  user, like `tracked`.
- `net_worth_settings`: one row per user with the return, horizon, inflation
  and target. No net worth value is ever stored.

| Request | Returns |
|---|---|
| `GET /api/net-worth?from=<period>` | Now, by account; what is left out and why; the daily line; the change of each period by line; the projection's starting inputs |
| `PUT /api/net-worth/settings` | Saves the projection inputs that are kept |

The rules live in `rahvo-domain` as pure functions, with a test that the lines
of every change add up to it. The projection's formula runs in the app, so a
simulation needs no request; its tests use the figures of
[example 3](#3-projection-and-simulation). Its results are estimates, so it
may use floats, rounded for display. Every real amount stays in minor units.

## Changes to other specs

With this PR, spec 08 points here (its open decisions A and B move to this
document). Once this spec is approved:

- **01**: `counts_in_net_worth` on Account.
- **02**: a past balance comes from the nearest earlier anchor
  ([above](#net-worth-on-a-day)); a transfer to an account kept by hand adds
  to its balance.
- **07**: nothing changes; its instalment plans give what is still to be billed.

## Out of scope

- Returns per asset, percentages and annualised rates (VISION).
- Counting only a share of an account (half of a joint one): with shared
  finances.
- Prices for assets no provider reports.
- Different returns per account, taxes on gains, and random or worst-case
  scenarios in the projection.
- Goals: the target here is a line on a calculator, not a plan item.

## Examples

### 1. One period

Period *December*, 27 Nov to 26 Dec.

| Account | 26 Nov | What happened | 26 Dec |
|---|---|---|---|
| BPI, checking | 1 850.00 | Salary +1 800.00, expenses −936.70, card statement −310.00, Wise Jar −150.00, Trading 212 −300.00 | 1 953.30 |
| Wise Jar, savings | 4 200.00 | +150.00 | 4 350.00 |
| Trading 212 | 11 900.00 | Deposit +300.00, of its own +200.00 (14.20 in dividends) | 12 400.00 |
| Card | −310.00 | Statement paid +310.00, purchases −180.00 | −180.00 |
| **Net worth** | **17 640.00** | | **18 523.30** |

Saved = 1 800.00 − 936.70 − 180.00 = **683.30**. Investments = 12 400.00 −
11 900.00 − 300.00 = **200.00**. Together, +883.30. The statement, the jar and
the deposit appear in no line.

### 2. A laptop in 6 instalments

600.00 on the card, the first 100.00 billed in the same period.

| | Saved | Instalments to come | Net worth |
|---|---|---|---|
| Period of the purchase | −100.00 | −500.00 | −600.00 |
| Each of the next 5 | −100.00 | +100.00 | 0.00 |

### 3. Projection and simulation

Net worth now 18 000.00, usual contribution 650.00.

| After | Put in | 0 % | 4 % a year | Simulating 900.00, 0 % |
|---|---|---|---|---|
| 6 months | 21 900.00 | 21 900.00 | 22 288.53 | 23 400.00 |
| 1 year | 25 800.00 | 25 800.00 | 26 661.99 | 28 800.00 |
| 5 years | 57 000.00 | 57 000.00 | 64 916.12 | 72 000.00 |
| 10 years | 96 000.00 | 96 000.00 | 121 996.75 | 126 000.00 |

*Put in* is at the usual 650.00. At 4 %, 25 996.75 of the 10-year value is what
it earned; with 2 % inflation, 121 996.75 is worth 100 079.83 in today's money.
A target of 50 000.00 is reached in month 50 at 0 % and month 43 at 4 %.

### 4. Connecting Trading 212 late

11 000.00 was deposited over two years, and the first value Rahvo sees, on 5
Dec, is 12 250.00. Until 4 Dec the account counts at cost, dashed. On 5 Dec the
line rises by 1 250.00, shown as *Growth from before Rahvo*, so December's
*Investments* line has only what happened from that day on.

## Open decisions

For the operator to choose. **Bold** is the recommendation, which the text
above follows.

1. **Where it lives.** **A second view of Analytics, with the figure on top of
   Accounts as a shortcut**: it shares periods and charts with Spending, and
   the phone's bar is full. Or inside Accounts only. Or a place of its own,
   which needs a fifth item on the phone's bar.
2. **Credit cards.** **Subtract all you owe, instalments still to come
   included.** Or only what has been billed, with the rest shown beside it
   as committed: net worth then falls 100 a month instead of 600 at once.
   Or leave cards out, which overstates what you have until each statement is
   paid.
3. **Investments before Rahvo knew their value.** **At cost, dashed, with the
   step shown as growth from before Rahvo.** Or start the account at its first
   value: nothing estimated, but the bank deposits look like losses until
   then.
4. **Accounts whose history starts later.** **Show the earlier line dimmed,
   naming what is missing.** Or start the line only when every account has a
   balance: cleaner, but one new bank can hide years of the others.
5. **Exchange rate for the past**, once #72 brings rates. **Each day at its
   own rate**, with the effect on its own line. Or everything at today's
   rate: no currency line, but past figures change every day.
6. **How to split the change** (includes spec 08's open decision B).
   **Saved and Investments, with investments split into dividends and
   interest, fees, and price and currency; amounts only.** Or just the two
   totals. Or also a percentage.
7. **Usual contribution.** You chose *Kept + Left* on PR #51. **Use *Saved*
   instead**: the same number when every account is tracked and counts, and
   the right one when some are not, because it looks at the accounts being
   projected. Or keep *Kept + Left* in every case.
8. **House, car and loans by hand.** **Not in this version.** Or allow
   assets and debts with a value you type and update. A mortgage without the
   house would sink the figure, so it is both or neither.
9. **When it is built.** **In steps: bank accounts, the line and the
   projection with M4; cards with M5; investments with M6.** Or all at once
   after M6.

### Already decided

From the operator's answers on PR #51 (spec 06) and PR #54 (spec 08):

- Every account with a known balance counts by default, with the option to
  exclude any.
- Investment accounts count, dividends and interest included, although they
  stay out of the month. Their part arrives with the accounts themselves
  (M6); without a reported value they count at cost.
- The projection shows a chart and values over months and years. The monthly
  contribution can be edited on the spot, only to simulate.
- One annual return, 0 % by default. Inflation off by default. A horizon of
  10 years, from 6 months to 40 years, with an optional target. All four are
  kept for the next visit.
