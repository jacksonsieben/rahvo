# 04 — The month

The screen Rahvo exists for: how much came in, how much is committed, how much
is free, and how much of that is still free today. Terms come from
[01 — Domain](01-domain.md).

## Periods follow the main income

A **period** starts on the day the main income is booked and ends the day
before the next one. Rahvo calls it a month in the interface and names it after
the calendar month it mostly covers ("December" for 27 Nov – 26 Dec). When two
months cover it about equally (a salary around the 16th), it takes the name that
follows the period before, so no month comes up twice or is skipped. If the
salary moves to an earlier day, the periods before may move a month back to make
room. Only two periods inside one calendar month share its name.

### Marking the main income

- Rahvo **suggests** a main income: a credit that recurs once a month from the
  same payer, at a similar amount, around the same day of the month.
- The user confirms it once ("this is my salary"). That creates the main income
  source: payer (counterparty name or IBAN), expected amount range, expected
  day window.
- **No payer named.** Some banks book the salary with no name nor IBAN, only a
  description that is the same every month ("PAGAMENTO DE VENCIMENTO"). Then the
  payer is that description on that account: in capitals, one space between
  words, without the words that hold a digit (references, dates). It is
  suggested, confirmed and detected like a named payer, with the same amount
  range and day; the app says what it recognises ("credits «PAGAMENTO DE
  VENCIMENTO» on Current account, around the 28th, between X and Y"). A credit
  with neither a payer nor such a description can't be confirmed.
- Until one is confirmed, periods are calendar months.

### Detecting each arrival

An incoming transaction is the main income when it matches the payer and falls
in the expected amount range (default ±25% of the median of the last arrivals).
Then:

- Its **booked date** starts a new period.
- A second match inside the same period (a bonus, a correction) is ordinary
  income in that period; it does not start another one.
- **Late salary.** After the expected window plus 3 days with no arrival, the
  current period stays open and the app says the salary is late. Nothing is
  invented.
- **Override.** The user can move any period's start date. The override is
  stored and wins over detection.
- Detection runs over the whole history whenever the source or new data
  changes, so periods are always consistent.

### Expected next start

The current period shows when the next salary is expected: the median day of
the month of recent arrivals, adjusted for weekends if the history shows it.
Daily figures ("free per day") use that date.

## The cascade

```
  Income received                     1000      main income + other income in the period
± Carried from last period             −80      see "Carry-over"
− Fixed                               −500      planned fixed items
− Saving                              −150      planned saving items (Wise Jar, savings account…)
− Variable (expected)                 −200      planned variable envelopes
= Free to spend                         70
− Unplanned so far                     −25      expenses linked to no plan item
− Overrun                              −10      what plan items went over their amount
= Free now                              35      · 9 days to salary · 3.90/day
```

Each line opens the transactions and plan items behind it (VISION: every
number explains itself).

### How each line is computed

For every plan item in the period, Rahvo compares **planned** with **actual**
(the sum of transactions linked to it):

| Item type | While the period is open | At close |
|---|---|---|
| `fixed` | Planned until paid; once paid, `min(planned, actual)` | `min(planned, actual)`; one never paid counts 0 and is flagged |
| `saving` | Planned until done; once done, `min(planned, actual)` | `min(planned, actual)` |
| `variable` | Planned: spending under the envelope is still reserved | `min(planned, actual)`: what was not spent returns to free |
| `expected_income` | Not counted until it arrives | Actual |

- **Overrun** is the part of any item's actual above its planned amount. An item
  counts at most its planned amount on its own line and the excess only here, so
  nothing is subtracted twice.
- An item the user **skips** for a period reserves nothing in it and is not
  flagged.
- **Unplanned** is every `expense` not linked to a plan item.
- **Refunds** reduce the line their transaction belongs to.
- **Transfers** count nowhere, except `saving` flows, which fill saving items
  (a saving transfer linked to no item still counts on the Saving line; one into
  the `account` of a saving item, linked to nothing by hand, is that item's, by
  the version of the period it falls in; with two items into one account, the
  one written first), and
  what is **taken from savings**: a transfer out of an account money put
  into is saving (a `savings` account, tracked or kept by hand, or a tracked
  `investment` account) into a tracked account that isn't for savings comes
  off the Saving line, once, on the date it left (the date it arrived, when
  the month can't see it leave). The line can go below zero; Free now
  rises by the amount. So what a savings account held before Rahvo's history
  starts, taken out and spent, is not a deficit carried month after month.
  Whether an account is for savings is its type: an account kept by hand gets
  it when it is added (`checking` unless the user says otherwise) and changes it
  in its row under Accounts, as a connected one does in its sheet; the month and
  every closed one are worked out again. Money to and from a `checking` account
  of one's own only moves.
- **On an investment account**, income and expenses (dividends, interest, fees)
  count nowhere: they stay inside it ([08](08-investments.md#the-month)).
- **Free now** can be negative. That is the point: it says the month is over
  budget, by how much.

### What a change would do

Before saving a transaction or a plan change, the app shows what it does to the
open month. `POST /api/month/preview` makes the change in a database transaction,
works the month out again, and rolls it back: the figures are the ones saving
gives, by the same rules, and nothing is stored. It covers writing, editing and
deleting a transaction, saying what one is (its flow, such as ignoring it),
linking it to a plan item, adding or changing a plan item, and skipping an item
for a period or expecting it again. The answer also lists the closed months the
change touches (`closed`), with their lines before and after.

### An item in months before the plan

An item can be extended to the closed months from before the user had a plan
([01](01-domain.md#plan-item)). They are worked out again as closed months, by
the rules above:

- What was **unplanned** and is the item's moves to its line, up to the planned
  amount; the rest is **overrun**. A saving moves from "other saving" to its item.
- An item with nothing paid counts 0, and is flagged as never paid.
- **What was left doesn't change**, nor what carries over, whatever the carry
  choice: at close an item takes only what was really spent, so the same money is
  just on another line.
- Analytics group those months by the new lines, and the usual pace of "Heavier
  than usual" follows, being unplanned + overrun of the last periods.

Before saving, the app asks: it names the number of closed months, and shows
the sum of each line over them before and after. Undo puts the item back.

### Items that don't come every month

Designed in issue #132 ([`docs/design/recurring/`](../design/recurring/)). An
item whose `repeat` is not `monthly`
([01](01-domain.md#items-that-dont-come-every-month)) counts in a period by its
occurrences, on its type's line, in one of two ways:

- **In its month** (`spread` false; the default for `once` and for items that
  come more often than every 3 months). The item is in the period only when an
  occurrence falls in it, and counts there exactly as a monthly item of its
  type: a fixed one is planned until paid, then `min(planned, actual)`. A
  period with no occurrence has nothing of it.
- **A part every month** (`spread` true; the default for fixed and variable
  items every 3 months or less often). Each period up to the one the next
  occurrence falls in puts a **part** aside on the item's line:
  what is still to put aside ÷ the periods left, that one included. *Still to
  put aside* is the amount less the parts of the earlier periods since the last
  occurrence, so an item added late, or whose amount changed, catches up. The
  part is committed like a fixed item: it is not given back at close, and
  nothing moves in the bank.
  - In the period the occurrence falls in, a payment up to what earlier periods
    put aside counts nowhere: those periods already counted it. The rest is
    counted as usual: up to this period's part on the line, above it as overrun.
  - Paid less than the amount, what was put aside and not used comes back to the
    period it is paid in, as a negative part on the line.
  - Skipping that occurrence, or ending the item, gives back what was put aside
    for it, in that period, the same way. So does changing it to every month.
    Moving its date keeps it: the parts that are left follow the new date.

An occurrence **paid early**, in a period before its own, counts in the period it
is paid in: up to the amount on the line, less what was put aside. Its own period
then has nothing of it, and the parts of the next one begin after that period.

An occurrence **not paid** in its period stays expected in the next period, on
the same line, until it is paid or skipped; it is not counted 0 at close as a
monthly fixed item is. The period it fell in keeps it reserved at close, so the
next ones don't reserve it again, and a payment in them counts nowhere but for
what goes above the amount, which is overrun. A window of `about_weeks` that hasn't come by the close
of the period it starts in moves to the next one without a signal.

A one-off expense ("I know I'll pay 90.00 on the 21st") is a `fixed` item with
`repeat: once`: reserved until it is paid, like rent.

The line's detail lists what falls in the period and the parts put aside apart,
each with its rhythm and date ("A part put aside · 385.00 of 420.00 · due 12
Jan").

### Saving is committed, not spent

Saving items behave like fixed items in the cascade (they come off the top),
but they are not expenses: analytics and "where did the money go" show them as
money kept, and the destination account's balance shows where it is.

## Carry-over

When a period closes, its result (**free now** at close) can carry into the
next period.

- **Default: carry all of it.** A deficit makes the next period start tighter;
  a surplus makes it start looser.
- **Opt out**, per period: carry **nothing**, or carry **part** (an amount the
  user enters). What is not carried stays in the closed period as its result
  and affects nothing after it.
- The question is asked at the top of the new period, until the user chooses
  (the default is a choice too) or books its first expense. Once chosen, Rahvo
  says what the choice did.
- The choice can be changed later, from the carried line; following periods are
  recomputed.
- The carried line shows where it came from ("−80 from November") and how much
  of the result was carried, and opens that period.

## Signals

- **Heavier than usual.** Unplanned + overrun compared with the median of the
  last 6 periods at the same day; shown when it is more than 1.5 times that and
  at least 50.00 above it, and only once 3 periods have closed.
- **Fixed item missing.** A fixed item whose usual due day has passed with no
  linked transaction. The usual day is the item's due day when the plan has one;
  without it, the day of the month it is usually paid: the median day of its
  first payment in each of the last 6 calendar months before the period, once 2
  months have one. Until then it is flagged only when the period closes.
  An occurrence of an item that doesn't come every month is flagged once its
  date has passed (the end of its window for `about_weeks`), and stays flagged
  in the periods after until it is paid, skipped or moved.
- **Coming up.** In the last 10 days of a period, an occurrence of at least
  50.00 that falls in the next period: what it is, when, and how much is
  already put aside. Said once; closing it hides it for that occurrence.
- **Salary late.** As above.

## Open

- Whether a surplus carried forward should go automatically towards a goal,
  once goals exist.
- Default currency for the cascade when accounts hold several currencies
  (assumed: the main income's currency, others converted at the booked rate).
  Until there are rates, the cascade is in the main income's currency (without
  one, the most common) and says how many transactions in others it left out.
