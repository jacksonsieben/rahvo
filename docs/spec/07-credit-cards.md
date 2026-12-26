# 07 — Credit cards

How Rahvo keeps a credit card: the card as an account, its statement and
closing day, paying the statement as a transfer, purchases split into
instalments, and what Enable Banking can and cannot bring of a card. Terms come
from [01 — Domain](01-domain.md); import from [02](02-import.md), transfers
from [03](03-transfers.md), the month from [04](04-month.md). Where this
document and 01 disagree, 01 wins until it is changed.

Milestone M5 ([ROADMAP](../ROADMAP.md)). The operator has settled every
choice in this spec ([Decided](#decided)). What BPI and ActivoBank share is
still to be checked with a real connection before M5's issues are written
(decision 9).

## Why a card needs its own spec

A credit card breaks the two shortcuts the rest of Rahvo relies on:

- **Spending and paying happen at different times.** A dinner on 3 December
  is paid by checking on 10 January. If Rahvo counted the payment, December
  would look cheap and January expensive, and the dinner itself would be
  invisible. If it counted both, the dinner would count twice.
- **One purchase can be paid over many months.** A 600.00 laptop in 6
  instalments is one decision but six debits. Counting 600 in the month of the
  purchase can make that month look broken; counting 100 a month hides that
  the next five months are already committed.

The rule that settles the first one is already in spec 01: **purchases are
expenses on the day of purchase; paying the statement is a transfer** from
checking to the card. The second one, instalments, is the new model in this
spec.

## The card account

A credit card is an **account** of kind `credit_card` (spec 01 lists it under
*later*; this spec adds it to `kind`).

| Field | Notes |
|---|---|
| `kind` | `credit_card`. A liability: its balance is what you owe, negative when you owe |
| `currency` | One card, one currency, as for every account. A card billed in two currencies is two accounts |
| `bank_limit_minor` | What the bank gives (`credit_limit`), when it does. Read again each time the bank is connected |
| `credit_limit_minor` | Typed by the user. It wins over the bank's, which no connection writes over; empty goes back to the bank's. Display only: neither enters a total |
| `closing_day` | Day of the month the statement closes (1–31; a short month uses its last day). Set by the user |
| `due_day` | Day of the month the statement must be paid. Set by the user |
| `pays_from` | Optional: the account that usually pays the statement. Helps the matcher ([Paying the statement](#paying-the-statement)) |
| `by_hand` | True when the card is kept by hand ([What stays by hand](#what-stays-by-hand)) |

`closing_day`, `due_day` and `pays_from` are settings, like `name` and
`tracked`: the user can change them and nothing in the record changes.

**Debit cards are not card accounts.** A debit card payment is already a
transaction on the checking account it draws from (Wise's card, BPI's debit
card). Nothing in this spec applies to it.

### Flows on a card account

| Transaction on the card | Flow |
|---|---|
| Purchase (money out) | `expense`, as anywhere |
| Refund or chargeback (money in, from a merchant) | `expense` with a positive amount: it reduces spending (spec 01) |
| Statement payment (money in, from your checking) | `transfer`, paired with the checking debit ([Paying the statement](#paying-the-statement)) |
| Interest, annual fee, late fee, currency fee | `expense`. The bank charged it; it is real spending |
| Cash advance (money out to your checking) | `transfer`, paired like any other transfer; its fee is an expense |

A transfer *to* a credit card is never `saving`: paying a debt is not putting
money aside.

## The statement

A **statement** (*fatura*) is everything booked on the card between two
closing days, and the amount due by the next due day.

- **Derived, never stored** (principle 3). The statement for a closing date is
  every card transaction with a **purchase date** after the previous closing
  date and up to this one, plus what was left unpaid from the one before
  ([Partial payment](#partial-payment-and-revolving-credit)). Its total, its
  due date and its paid status are computed.
- **Purchase date** is the card transaction's `transaction_date` when the
  bank reports it (Enable Banking: "for card transaction: date of the
  transaction"), otherwise `booked_on`: the day the purchase shows on the
  statement. *Decided* (decision 2). A purchase in instalments is the
  exception: each statement has only the instalment it bills
  ([On the statement](#on-the-statement)).
- **Closing dates** come from `closing_day`. When the bank closes on a
  different day one month (a weekend, a holiday), the user can move that
  statement's closing date; the override is stored, like a period override in
  spec 04, and wins. A statement is known by the month of its *usual* closing
  date, so it keeps its name when the date moves, and a date can't pass its
  neighbours'.
- **The one to look at** first is the last closed one until it is paid, then
  the open one.
- **Paid status.** A statement is *paid* when transfers into the card dated
  between its closing date and the next one add up to at least its total;
  *partly paid* when they add up to less; *due* before the due date with
  nothing paid; *overdue* after it.
- When the bank reports a statement balance (a balance type it calls the
  closing or "previously closed booked" balance, `PRCD`, see
  [What Enable Banking brings](#what-enable-banking-brings)), Rahvo shows the
  difference between it and the derived total, as it does for any account
  ("Rahvo is 12.30 off from the bank"). It does not replace the derived one.

The card screen shows the open statement (so far, closes on 27 Dec), the last
closed one (total, due 10 Jan, paid / not yet) and the list behind each.

### Partial payment and revolving credit

Most cards in Portugal and Brazil let you pay less than the total (a minimum,
or a fixed percentage) and carry the rest at interest. *Decided* (decision 8):
M5 supports this as follows.

- What a payment leaves unpaid moves into the next statement as a line
  "unpaid from November". The purchases behind it already counted, in their
  own months; carrying the debt does not count them again.
- The interest the bank charges on it is an expense on the day the bank books
  it, like any fee.
- The month warns when a statement closed partly paid: "December's card
  statement was not paid in full: 220.00 rolls over at interest."

## What is owed

The card says **all that is left to pay**, the instalments to come included,
and when each part is asked for: the last closed statement, the open one so
far, and the instalments of the statements after it. Derived, never stored.

It starts from the card's balance, but balances differ in what they count of a
purchase in instalments:

- **Worked out from the card's own lines** (a card kept by hand): a purchase
  booked whole (shape B) is all in it; an instalment with a line of its own
  (shape A) only once the line comes.
- **Given by the bank:** either of these, or only what the bank has billed so
  far. A card with its statements paid then says that 0.00 is owed, with
  instalments still to come.

So for a balance of the bank, Rahvo compares what it has beyond the statements
with the instalments not billed yet, takes the closest reading (it counts none
of them, those of shape B, those of shape A, or all), and adds what is left
out. When that changes the figure, the card shows the bank's next to it. What
the balance has and no statement does (from before the history starts) is a
line of its own. The balance in the record stays what the bank said.

In a [fixed payment](#interest-on-instalments), the instalments to come count for
what they pay of the purchase: their interest isn't owed until a statement asks
for it, and paid off early it never is. The interest of the open statement counts,
as that statement asks for it, also before the bank has a line of it.

*Available* is the limit minus all that is owed, never below zero.

## Paying the statement

Paying the statement is a **transfer** from checking to the card (spec 01).
Both sides count nowhere in the cascade (spec 04). It is found by the
transfer matcher of [03](03-transfers.md), with the differences below.

### When both sides are synced

The checking debit ("PAGAMENTO CARTAO", "Liquidação cartão crédito") and the
card credit are an ordinary candidate pair. What is different:

- **No IBAN on the card side.** A card account usually has no IBAN, so the
  two IBAN signals rarely fire. Two card signals take their place:

  | Signal | Weight | Notes |
  |---|---|---|
  | **Debit account is the card's `pays_from`** | 0.20 | Only when the credit is on a `credit_card` account |
  | **Amount equals a statement total** | 0.20 | The credit equals the total of the card's last closed statement, to the cent |

  With them, the usual case (same amount, 1 day apart, from `pays_from`,
  equal to the statement) scores 0.40 + 0.15 + 0.20 + 0.20 = 0.95 and is
  auto-accepted. Without `pays_from` it scores 0.75 and is asked once; the
  answer becomes a rule, as in spec 03. *Decided* (decisions 7 and 12): these
  weights are the defaults, and each user can adjust them in the card
  account's settings.
- **Why it matched is shown:** a payment matched by its score lists the
  signals that made it, what each was worth, and the statement it equals.
- **Date window.** This window is for pairing the two sides of one payment.
  It counts from the day the money left checking (the debit's `booked_on`)
  to the day the card books the money in. The statement's due date plays no
  part in it. Some card issuers book the payment on the card days after it
  left checking. The window is the same −1 / +5 days as for other transfers
  (*Decided*, decision 6).

### When the card is not synced

When the card is kept by hand, or the bank shares only the checking account,
there is no credit side. The card account still exists (kept by hand,
`connection_id` null), so the payment is a **transfer to an external own
account** (spec 03, shape 2): the debit is paired with the card account as
`counter_account_id`.

- A debit is proposed as a card payment when its description says that a
  card was paid ("PAG CARTAO", "Liquidação cartão crédito"), or a rule says so.
  Review asks "Did this pay BPI Gold?" once for all the debits with the same
  words. The first answer becomes a rule ("payments from BPI with 'PAG CARTAO'
  are a transfer to BPI Gold"), and so does "No, it's something else".
- Only debits since the card is in Rahvo are proposed: from the day it was
  added, or from its first balance or line when that is earlier. A payment
  before that is for purchases Rahvo never had, so it stays an expense.
- **Without a card account the payment is an expense**, for good, on the
  day it leaves checking (*Decided*, decision 5). The card is then just a way
  of paying: Rahvo never sees its purchases one by one, and does not ask the
  user to add the card. A user who wants the purchases adds the card account;
  from then on its payments pair as above, as transfers, so purchases on it
  never count a second time through the payment.

## Instalments

A purchase split into instalments (*parcelas*, *pagamento fracionado*) is one
purchase paid over several statements.

### What banks report

Two shapes, both seen in practice, and Rahvo must handle each:

| Shape | What the card shows | Typical where |
|---|---|---|
| **A. One line per instalment** | Each month, a new transaction of one instalment ("LOJA X 03/06", −100.00). The full purchase never appears as one line | Brazil (*parcelado*) |
| **B. One line for the whole purchase** | The purchase is booked once at its full amount (−600.00); the bank spreads only what you owe, so each statement asks for a sixth of it (sometimes with interest as separate lines) | Portugal (*fracionamento*), many EU issuers |

### The model

An **instalment plan** is an interpretation row (it can be undone, principle
2). It holds only what the user said (`instalment_plans`):

| Field | Notes |
|---|---|
| `transaction_id` | Shape B: the full-amount purchase. Shape A: any one of its instalments. The card is this transaction's account |
| `count` | Shape B: number of instalments, 2 to 99. Shape A: empty, the lines say it |
| `total_minor` | Shape B, in equal parts: what is paid in the end; more than the purchase with interest inside. In a [fixed payment](#interest-on-instalments): what the purchase cost. Shape A: empty |
| `rate_millipct`, `tax_millipct` | Shape B, in a [fixed payment](#interest-on-instalments): the interest of a year (TAN) and the tax on that interest, in thousandths of a percent (9.9% is 9900). Empty: equal parts |
| `first_month` | Shape B: the month of the first statement that bills one: the purchase's own, or one of the next two. Shape A: empty |
| `ended_month`, `ended_why` | The statement it ends at, and `paid_off` or `refunded`. Empty while it runs |

What the user corrects of one instalment is an interpretation row too
(`instalment_corrections`: [Correcting an instalment](#correcting-an-instalment)).

The rest is **derived, never stored** (principle 3): in equal parts each
instalment is `total / count`, with the rounding difference on the first one
(the way issuers do it), and in a fixed payment it follows from the interest;
which statement bills it, and whether it was billed, is on the
open statement or is still to come, follow from the closing dates.

In shape A, the lines of one purchase are found by what they say: the same
merchant and `count`, about the same amount, and numbers that fit their
months. So a later instalment joins its plan on its own, and the plan knows
which ones have arrived and which are still to come.

How a plan is found:

- **Shape A:** a suggestion when a card transaction's description ends with
  `NN/MM` or `PARC NN/MM` (and the bank's own variants): `MM` is `count`,
  `NN` places it. Review asks it once for the purchase ("Is this instalment 2
  of 4?"); until then its lines count like any purchase. "Not instalments" is
  kept (`declined_instalments`), covers the purchase's other lines, and can be
  taken back from any of them. Nothing is asked of a purchase whose last
  instalment is already in the past, nor of a lone line whose `NN/MM` may be
  its date.
- **Shape B:** the split is often decided after the purchase, in the bank's
  app, so the purchase line itself may not say it. *Decided* (decision 4):
  Rahvo takes the plan from the bank's data wherever the bank gives it (the
  description, other fields in `raw`, a later line for the spread or its
  interest). Where that is checked is part of the validation in
  [At the banks of spec 02](#at-the-banks-of-spec-02). When the bank does not
  give the plan, the user says how many instalments: "Split in 6".

### On the statement

*Decided* (decision D1): **a split purchase is on each statement as the
instalment that statement bills, never whole.**

- Shape B: the statement of the month it was bought in does not have the 600.
  It has the first instalment, 100, if it bills one; each of the next
  statements has its own. So a statement's total is what the bank asks for,
  and "equals a statement total" ([Paying the statement](#paying-the-statement))
  works.
- Each one says **where it came from**: the original purchase, the day it was
  bought and its place ("Laptop · Instalment 3 of 6 · bought 8 Oct"). It is
  dated on the statement's closing date.
- The statement's total tells purchases from "Instalments billed".
- What is owed on the card does not change: the purchase stays whole in the
  record and in the card's balance.
- Shape A needs nothing: the bank's lines are the instalments, each on the
  statement of its own day.

### Instalments in the month

*Decided* (decisions 1 and 2): **the total of a purchase in instalments is
committed, but it is spread over the months it is paid in.** Each instalment
counts in the period of the statement that bills it, as an expense on its
statement's closing date. The full amount does not count on the purchase
day.

- Shape A already behaves this way on its own: each instalment is a
  transaction. The plan only adds the instalments still to come.
- Shape B needs the plan: the full-amount purchase is replaced in the month by
  its instalments. The purchase transaction stays in the record and in the
  card's balance; the statements, the month and analytics count the plan's
  instalments instead of it, so the 600 is never counted on top of the six
  100s.
- Each instalment is a **fixed** amount of the month that bills it: *Free*
  already has it discounted, like any bill on Fixed (decision D1).
- **Future instalments are committed.** For every open plan, the instalments
  due in later periods are shown in those periods as committed, on the
  **Fixed** line of the cascade, and in a line on the month screen: "Already
  committed next month: 240.00 in 3 card instalments." When a period opens,
  its instalments are already there; nothing is typed.
- **Paying off early** (the bank lets you settle the rest at once): the user
  ends the plan at that statement; the remaining amount counts there. In shape
  A the bank's own line for the rest does, and no instalment is expected after
  it.
- **Refund of a split purchase:** the refund is an expense with a positive
  amount on its day, as any refund; the user ends the plan at that statement.

### Interest on instalments

Instalments with interest ("6x com juros", TAEG on a *fracionamento*): the
interest is an expense. A purchase booked whole (shape B) is split in one of two
ways, which the user chooses:

- **Equal parts:** what is paid in the end, divided by the count. Without
  interest, or when all the user knows is what they will pay in the end:
  `total_minor` is that, and the plan shows how much more than the purchase it
  is.
- **Fixed payment** (*prestação fixa*; ActivoBank's *pagamento fracionado*):
  every month asks for the same, with the interest and the tax on it inside. So
  the part that pays the purchase, the *capital*, starts small and grows. Dividing
  the purchase in equal parts and adding the bank's lines of interest gives other
  totals than the bank's, and a statement paid in full looks partly paid.

The fixed payment is worked out from the interest of a year (TAN) and the tax on
the interest (in Portugal, the 4% *imposto do selo*):

```
i        = TAN / 12 × (1 + tax)
payment  = purchase × i / (1 − (1 + i)^−count)
each month:
  interest = owed × TAN / 12
  tax      = interest × tax
  capital  = payment − interest − tax
  owed     = owed − capital
the last one: capital = all that is owed
```

730.00 in 3 at 9.9% and 4%: 247.52 a month, with a capital of 241.26, 243.33 and
245.41. Each figure is rounded to the cent, so the last payment may be a cent off
(247.51). A plan that ends early has the interest of the statement it ends at,
and none after it.

**The bank's own lines.** The bank books the interest and its tax as lines of
their own. In a fixed payment they are already inside the instalment, so each is
matched with the purchase it is of, and then:

- its amount takes the place of the one worked out, and the capital is what the
  same payment leaves. The statement is then what the bank asks for, to the
  cent, however the bank rounds;
- it is not a line of the statement, of the month or of analytics anymore: like
  the purchase itself, it is counted through the instalment, on the Fixed line
  and in the purchase's category. The transaction stays in the record and in the
  card's balance.

A line is the interest of an instalment when it says so ("JUROS", "interest"), it
is on the statement that bills the instalment, and its amount is within 10% (or
0.02) of the one worked out; the closest pairs go first. The tax is found the same
way ("IMP DO SELO S/JUROS", "imposto", "IOF"). When the bank words it some other
way, or books it on the next statement, the user says which line it is. In equal
parts nothing is matched: the bank's lines of interest stay lines.

**The tax on the split itself** ("IMP DO SELO S/PAG FRAC") is charged once, in the
first month, and is in no instalment: it stays an expense of its own, on its day.

### Correcting an instalment

The user can say, of each instalment of a purchase booked whole:

- **its capital.** The others keep theirs, and the last one that wasn't corrected
  takes the difference, so together they always pay the purchase. In a fixed
  payment the interest of the ones after it follows from what is then owed.
- **which of the bank's lines** are its interest and its tax, in a fixed payment.

What isn't said is worked out, and saying nothing again goes back to that. A
purchase written again with another amount loses the capitals that were said.

## The cascade

Nothing new in the cascade's lines (spec 04); the card only feeds them:

| What | Line |
|---|---|
| A purchase not in a plan, linked to a plan item | That item's line, as for any expense |
| A purchase not in a plan, linked to nothing | Unplanned |
| An instalment (shape A transaction or shape B plan) | Fixed, as committed money (*Decided*, decision 3) |
| Interest and its tax inside the instalments of a [fixed payment](#interest-on-instalments) | Fixed, in the instalment |
| Other interest and fees | Unplanned, unless linked to a plan item |
| The statement payment | Nowhere: a transfer |
| Unpaid balance carried to the next statement | Nowhere: the purchases already counted |

Card purchases are counted by **purchase date**, so they fall in the period
when they were made, not the one when the statement is paid. A card statement
crossing a salary day is normal and changes nothing.

**Checking balance vs. free.** Card spending lowers *Free now* at once, while
the checking balance drops only when the statement is paid. The month screen
says so when it matters: "Free now 35 · card statement of 410 due on 10 Jan,
already counted."

## What Enable Banking brings

What the Enable Banking API can carry for a card, from its API reference:

| What | Field | Notes |
|---|---|---|
| A card account | `cash_account_type: CARD` | "Used for card payments only". Rahvo today maps every non-`SVGS` type to `checking`; M5 maps `CARD` to `credit_card` (the user can change it, as for `kind` today) |
| The masked card number | `account_id.other` with `scheme_name: CPAN` | "Card PAN (masked or plain)". A card account usually has no IBAN, so identity falls back to `identification_hash`, or to the masked PAN in place of the IBAN (spec 02, *Account identity*) |
| The limit | `credit_limit` | "Maximum credit or overdraft allowed", a decimal number in the currency's major units, like every amount. Stored as `bank_limit_minor`. ActivoBank sends a hundredth of it ("20.00" for 2,000.00): Rahvo multiplies it by 100, for that bank only, and only below 500.00, so that a limit sent right one day stays. Any bank may send a wrong one, so the user's wins |
| The purchase date | `transaction_date` | "For card transaction: date of the transaction" |
| The merchant's category | `merchant_category_code` | ISO 18245. Useful to categories (spec 05), not to this spec |
| Foreign currency | `exchange_rate`, `instructed_amount` | As in spec 02: kept in `raw`, shown, not in totals |
| Balances | `balance_type`: `CLBD`, `ITAV`, `PRCD`, `OPBD`, … | Each bank gives a few. `PRCD` (previously closed booked) is, where given, the last statement; `CLBD`/`ITBD` the amount owed now, which may leave out the instalments not billed yet ([What is owed](#what-is-owed)) |
| Statement, closing day, due day, minimum payment | — | **Not in the API.** Closing and due day are set by the user |
| Instalment plans | — | **Not in the API.** At most the description (`03/06`) in `remittance_information` |

Enable Banking has no separate card-accounts endpoint: a card the bank shares
comes as an ordinary account in the session, read with the same
`/accounts/{uid}/balances` and `/transactions` calls. Nothing in the sync of
spec 02 changes.

### At the banks of spec 02

What each bank shares for cards through Enable Banking is **not documented
publicly**; it depends on what the bank's PSD2 interface exposes. *Decided*
(decision 9): this is checked against a real connection in restricted mode
before M5's issues are written, so that every point is settled first. Until
then this spec assumes cards are kept by hand. The check also looks for the
instalment plan (decision 4): the wording on the lines, and any field in
`raw` that gives the count or the remaining instalments.

| Bank | Credit cards | Expected through Enable Banking | To check |
|---|---|---|---|
| **BPI** | Issues credit cards | Unknown. PSD2 requires access to card accounts that are payment accounts, but many Portuguese banks share only current and savings accounts | Does the session list a `CARD` account? With transactions? `transaction_date`? `credit_limit`? Which balance types? Where does an instalment plan show? |
| **ActivoBank** | Issues credit cards | Shares the card, with its transactions, a balance that may leave out instalments not billed yet, and a hundredth of its limit (issue #107) | Which balance types? |
| **Wise** | **No credit card**: its card is a debit card on the balances | Nothing to bring: card payments are already transactions on the Wise balances | — |

## What stays by hand

When the bank does not share the card (or until it is checked that it does):

- **The card account** is declared by hand: name, currency, closing and due
  day, limit, `pays_from`. Same kind, same statement, same matching of the
  payment (as an external own account).
- **Purchases** are typed by hand on it, like any manual transaction (spec
  02), with an optional "split in N" that creates the instalment plan.
- **Or the statement only.** The user types each statement as one manual
  transaction (the total, dated on the closing day) instead of each purchase.
  Coarser, but the payment still pairs with it and nothing counts twice.
  The user chooses one way or the other for each card (*Decided*, decision
  11).
- **Instalments, closing day, due day, interest rate**: always by hand, even
  for a synced card (they are not in the API).

Importing the bank's statement file (PDF, CSV) is out of scope for M5.

## Decided

The operator's answers on PR #53. The numbers are those of the first draft's
open decisions; 12 came up on the way.

1. **Instalments in the month:** each instalment counts in the period of the
   statement that bills it. The instalments still to come show as committed
   in their periods.
2. **Which date puts a purchase in a period:** for a purchase in
   instalments, the total is committed but spread over the months it is
   paid in (as in 1). For a purchase paid at once, the purchase date as the
   statement shows it (`transaction_date`, else `booked_on`).
3. **Line of the cascade for instalments:** Fixed.
4. **Plans the bank splits after the purchase (shape B):** take the plan from
   the bank's data wherever it is given, which the validation of decision 9
   looks for. Otherwise the user says how many instalments.
5. **Statement payment when the card has no account in Rahvo:** an expense,
   for good, on the day it leaves checking. Rahvo does not ask to add the
   card: the card is just a way of paying, and its purchases are never seen
   one by one.
6. **Date window for statement payments:** the same −1 / +5 days as spec 03,
   counted from the day the money left checking to the day the card books it
   in. The due date plays no part.
7. **The two card signals:** `pays_from` 0.20 and "equals a statement total"
   0.20 by default, and adjustable (by whom: decision 12).
8. **Revolving credit:** supported, as in this spec (unpaid rolls over,
   interest is an expense, a warning).
9. **What BPI and ActivoBank share:** validated with a real connection in
   restricted mode before M5's issues are written, so every point is settled
   first. That includes where the instalment plan comes from (decision 4).
10. **Several cards on one statement** (a main card and an extra card on the
    same contract): one Rahvo account per statement. The extra card's
    purchases are on it, and only the description tells them apart.
11. **A statement typed by hand,** for a card the bank does not share: the
    user chooses, for each card, between typing each purchase and typing each
    statement as one line (the total, on the closing day).
12. **Who adjusts the card signals:** each user, in the card account's
    settings.

And one that the design raised (`docs/design/cards/`), answered on issue #89:

- **D1. A split purchase on the statement (shape B):** each instalment is a
  fixed amount in the months of the split, so *Free* counts with it, and each
  statement bills only its own instalment, saying which purchase it came from.
  The whole purchase is on no statement.
