# 07 — Credit cards

How Rahvo keeps a credit card: the card as an account, its statement and
closing day, paying the statement as a transfer, purchases split into
instalments, and what Enable Banking can and cannot bring of a card. Terms come
from [01 — Domain](01-domain.md); import from [02](02-import.md), transfers
from [03](03-transfers.md), the month from [04](04-month.md). Where this
document and 01 disagree, 01 wins until it is changed.

Milestone M5 ([ROADMAP](../ROADMAP.md)). This spec is a draft. The operator
has settled most of its choices (marked *Decided*). The choices still marked
*Assumed* are listed under [Open decisions](#open-decisions), each with the
option the spec is written around.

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
| `credit_limit_minor` | From the bank (`credit_limit`) when it gives one, else typed by the user. Display only: it never enters a total |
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
  exception: its instalments count in the statements that bill them
  ([Instalments in the month](#instalments-in-the-month)).
- **Closing dates** come from `closing_day`. When the bank closes on a
  different day one month (a weekend, a holiday), the user can move that
  statement's closing date; the override is stored, like a period override in
  spec 04, and wins.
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
  answer becomes a rule, as in spec 03. *Decided* (decision 7): these weights
  are the defaults, and they can be adjusted (who adjusts them is open
  decision 2).
- **Date window.** This window is for pairing the two sides of one payment.
  It counts from the day the money left checking (the debit's `booked_on`)
  to the day the card books the money in. The statement's due date plays no
  part in it. Some card issuers book the payment on the card days after it
  left checking. *Assumed:* the same −1 / +5 days as other transfers; see
  open decision 3.

### When the card is not synced

When the card is kept by hand, or the bank shares only the checking account,
there is no credit side. The card account still exists (kept by hand,
`connection_id` null), so the payment is a **transfer to an external own
account** (spec 03, shape 2): the debit is paired with the card account as
`counter_account_id`.

- A debit is proposed as a card payment when its description matches the
  card wording for its bank, or a rule says so. The first answer becomes a
  rule ("payments from BPI with 'PAG CARTAO' are a transfer to BPI Gold").
- **Without a card account the payment would be an expense**, and the
  purchases, if typed by hand, would count a second time. So when Rahvo
  sees card-payment wording on a debit and the user has no card account, the
  review queue asks: "This looks like a credit card payment. Add the card?"
  *Assumed*; see open decision 1.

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
2):

| Field | Notes |
|---|---|
| `account_id` | The card account |
| `purchase_tx_id` | Shape B: the full-amount purchase. Shape A: the first instalment seen |
| `total_minor` | The whole purchase |
| `count` | Number of instalments |
| `first_statement` | Closing date of the first statement that bills one |
| `instalment_minor` | Derived: `total / count`, the rounding difference on the first one (the way issuers do it) |
| `source` | `user` · `rule` · `suggestion` (spec 01) |

In shape A, each later instalment transaction is **linked** to the plan (an
annotation, like a plan-item link), so the plan knows which instalments have
arrived and which are still to come.

How a plan is found:

- **Shape A:** a suggestion when a card transaction's description ends with
  `NN/MM` or `PARC NN/MM` (and the bank's own variants): `MM` is `count`,
  `NN` places it. Later instalments of the same merchant, amount and `MM` link
  to the same plan.
- **Shape B:** the split is often decided after the purchase, in the bank's
  app, so the purchase line itself may not say it. *Decided* (decision 4):
  Rahvo takes the plan from the bank's data wherever the bank gives it (the
  description, other fields in `raw`, a later line for the spread or its
  interest). Where that is checked is part of the validation in
  [At the banks of spec 02](#at-the-banks-of-spec-02). When the bank does not
  give the plan, the user says how many instalments: "Split in 6".

### Instalments in the month

*Decided* (decisions 1 and 2): **the total of a purchase in instalments is
committed, but it is spread over the months it is paid in.** Each instalment
counts in the period of the statement that bills it, as an expense on its
statement's closing date. The full amount does not count on the purchase
day.

- Shape A already behaves this way on its own: each instalment is a
  transaction. The plan only adds the instalments still to come.
- Shape B needs the plan: the full-amount purchase is replaced in the month by
  its instalments. The purchase transaction stays in the record (and in the
  card's statement and balance); the month and analytics count the plan's
  instalments instead of it, so the 600 is never counted on top of the six
  100s.
- **Future instalments are committed.** For every open plan, the instalments
  due in later periods are shown in those periods as committed, on the
  **Fixed** line of the cascade, and in a line on the month screen: "Already
  committed next month: 240.00 in 3 card instalments." When a period opens,
  its instalments are already there; nothing is typed.
- **Paying off early** (the bank lets you settle the rest at once): the user
  ends the plan at that statement; the remaining amount counts there.
- **Refund of a split purchase:** the refund is an expense with a positive
  amount on its day, as any refund; the user ends the plan at that statement.

### Interest on instalments

Instalments with interest ("6x com juros", TAEG on a *fracionamento*): the
interest is an expense. When the bank books it as its own lines, nothing more
is needed. When it is inside each instalment, `total_minor` is what you will
pay in the end, and the plan shows how much more than the purchase that is.

## The cascade

Nothing new in the cascade's lines (spec 04); the card only feeds them:

| What | Line |
|---|---|
| A purchase not in a plan, linked to a plan item | That item's line, as for any expense |
| A purchase not in a plan, linked to nothing | Unplanned |
| An instalment (shape A transaction or shape B plan) | Fixed, as committed money (*Decided*, decision 3) |
| Interest and fees | Unplanned, unless linked to a plan item |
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
| The limit | `credit_limit` | "Maximum credit or overdraft allowed". Stored as `credit_limit_minor` |
| The purchase date | `transaction_date` | "For card transaction: date of the transaction" |
| The merchant's category | `merchant_category_code` | ISO 18245. Useful to categories (spec 05), not to this spec |
| Foreign currency | `exchange_rate`, `instructed_amount` | As in spec 02: kept in `raw`, shown, not in totals |
| Balances | `balance_type`: `CLBD`, `ITAV`, `PRCD`, `OPBD`, … | Each bank gives a few. `PRCD` (previously closed booked) is, where given, the last statement; `CLBD`/`ITBD` the amount owed now |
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
| **ActivoBank** | Issues credit cards | Unknown, same questions | Same |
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
  *Assumed*; see open decision 5.
- **Instalments, closing day, due day, interest rate**: always by hand, even
  for a synced card (they are not in the API).

Importing the bank's statement file (PDF, CSV) is out of scope for M5.

## Decided

The operator's answers on the first draft (PR #53). The numbers are the
draft's.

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
7. **The two card signals:** `pays_from` 0.20 and "equals a statement total"
   0.20 by default, and adjustable. Who adjusts them is open decision 2
   below.
8. **Revolving credit:** supported, as in this spec (unpaid rolls over,
   interest is an expense, a warning).
9. **What BPI and ActivoBank share:** validated with a real connection in
   restricted mode before M5's issues are written, so every point is settled
   first. That includes where the instalment plan comes from (decision 4).

## Open decisions

Still for the operator to choose. Each says what this spec assumes; the spec
changes if another option is chosen.

1. **Statement payment when the card is not synced and no card account
   exists** (draft's 5). *Assumed:* the review queue asks "This looks like a
   card payment. Add the card?", and until that is answered the payment
   counts as an expense. Alternative: a card with no account in Rahvo is
   only a way of paying: the payment stays an expense for good, on the day
   it leaves checking, and the purchases are never seen one by one.
2. **Who adjusts the card signals** (new, from decision 7). *Assumed:* each
   user, in the card account's settings, with the defaults above.
   Alternative: the operator, for the whole instance, in the server's
   configuration.
3. **Date window for statement payments** (draft's 6). The window counts
   from the day the money left checking to the day the card books it in; the
   due date plays no part. *Assumed:* the same −1 / +5 days as spec 03.
   Alternative: a wider window (e.g. +10) only for credits on a
   `credit_card` account, for issuers that book the payment late.
4. **Several cards on one statement** (draft's 10): a main card plus an
   extra card on the same contract (for a partner, say), billed on one
   statement. *Assumed:* one Rahvo account per statement. The extra card's
   purchases are on it, and only the description tells them apart.
   Alternative: one account per card, with a shared statement and one
   payment that pays both.
5. **A statement typed by hand** (draft's 11), for a card the bank does not
   share. *Assumed:* the user chooses: type each purchase, or type each
   statement as one line (the total, on the closing day). Alternative: only
   each purchase, so that categories and analytics see what was bought. One
   line per statement says only "card, 410.00".
