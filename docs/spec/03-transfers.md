# 03 — Transfers

How Rahvo finds the two sides of money moving between your own accounts, how
sure it has to be before it counts a pair without asking, how it asks when it is
not sure, and how every pair can be undone. Terms come from
[01 — Domain](01-domain.md); transactions arrive as described in
[02 — Import](02-import.md).

Why it matters (VISION): moving 500 from one of your accounts to another must
not show up as 500 spent and 500 earned. A transfer counts nowhere in the
month's cascade, except a `saving` transfer, which fills saving items
([04](04-month.md)).

Everything here lives in the **interpretation layer**. The matcher reads
transactions and writes `transfer` rows; it never touches the record
(principles 1 and 2).

## What the matcher produces

For each user, the set of `transfer` rows (spec 01):

| Shape | `debit_tx_id` | `credit_tx_id` | `counter_account_id` | Meaning |
|---|---|---|---|---|
| **Pair** | set | set | null | Both sides are on synced accounts and both were found |
| **To an external own account** | set | null | an account with no connection | The money left for an account of yours Rahvo does not sync |
| **In transit** | set | null | a synced account | The money left for one of your synced accounts; the credit side has not been seen yet |
| **From an external own account** | null | set | an account with no connection | The money came from an account of yours Rahvo does not sync |

A transaction in a transfer gets the flow `transfer`, or `saving` when the
destination account is of kind `savings` or `investment` (spec 01). Both sides
of a pair carry that flow; the month counts a saving once, on the debit side's
booked date.

"In transit" is new relative to spec 01, where `counter_account_id` only meant
an external account. It reuses the same column: the destination is known, the
credit is not.

## Which transactions are candidates

A transaction can take part in matching when:

- it is **booked** (pending transactions are never matched: they are replaced
  on every sync, spec 01);
- it is on an account of the user's, tracked or not, or on an external own
  account. An untracked account is still a side: money to it is not an expense
  (spec 08, decision 10);
- it is not already in a `user` transfer;
- it has no `user` flow other than `transfer` (if the user said "this is an
  expense", it is one);
- its flow is not `ignored`.

A **candidate pair** is one debit (amount < 0) and one credit (amount > 0)
that pass every hard check:

1. **Different accounts**, both of the same user.
2. **Compatible amounts** (next section).
3. **Date window:** `credit.booked_on − debit.booked_on` between **−1 and +5
   days** (calendar). −1 allows a credit booked first, which happens when banks
   cut their day at different hours. +5 covers a SEPA credit sent on a Friday
   before a bank holiday. `value_on` is used instead of `booked_on` when both
   sides have one.
4. **Not rejected:** the user has not said "these two are not a pair"
   ([Undo](#undo-and-recompute)).

## Signals and confidence

Each candidate pair gets a **confidence** between 0 and 1: the sum of the
signals below, capped at 1. Weights are defaults in code, versioned with the
matcher (`matcher_version` on each row), not user settings.

| Signal | Weight | Notes |
|---|---|---|
| **Amount, same currency** | 0.40 | `−debit.amount_minor == credit.amount_minor`, exactly |
| **Amount, across currencies** | 0.30 | Within tolerance of the expected rate (below) |
| **Date** | 0.20 · 0.15 · 0.10 · 0.05 | Same day · 1 day apart · 2–3 days · 4–5 days (or −1) |
| **Debit points at the credit's account** | 0.30 | `debit.counterparty_iban` equals the IBAN of the credit's account |
| **Credit points at the debit's account** | 0.30 | `credit.counterparty_iban` equals the IBAN of the debit's account |
| **Debit points elsewhere** | −0.30 | `debit.counterparty_iban` is set and is neither the credit account's IBAN nor any IBAN of yours. A penalty, not a hard check: a top-up can go through the provider's collection IBAN (Wise does this) |
| **Shared provider reference** | 0.60 | Both sides carry the same provider reference in `raw` (e.g. a Wise conversion between two balances of one profile) |
| **Own name** | 0.10 | The counterparty name matches one of the user's own names (set in the profile, normalised: case, accents, word order) |
| **Transfer wording** | 0.05 | Description contains a transfer keyword for the account's bank (`TRF`, `Transferência`, `Transfer to`…), from a small per-language list |
| **Learned rule** | sets 1.0 | A rule says this debit goes to this account ([Rules](#from-answers-to-rules)) |

What the numbers mean in practice:

- Same amount, same day, nothing else: **0.60**, asked.
- Same amount, same day, one IBAN matches: **0.90**, accepted.
- Same amount, 3 days later, both IBANs match: **1.00**, accepted.
- Wise EUR → Wise BRL conversion with a shared reference: **1.00**, accepted.
- 200 EUR out, 1 236 BRL in, same day, no IBAN, no reference: **0.50**, asked.

### Amounts across currencies

When the two accounts have different currencies, the expected credit is the
debit converted at a **reference rate** for the debit's booked date:

1. The rate the provider reports, when the payload has one (`raw`: exchange
   rate or instructed amount, as in [02](02-import.md)).
2. Otherwise the ECB daily reference rate (stored per day, fetched by the
   server; Rahvo never sends user data to fetch it).

The pair is compatible when the actual credit is within **±3 %** of the
expected one. Providers add a spread and fees; 3 % covers the common ones.

### Same currency, different amounts

Off by default: a same-currency pair must match to the cent. A fee taken from
the amount in flight (credit 99.50 for debit 100.00) is **not** matched
automatically; it lands in the queue only if a rule allows a fee tolerance for
that pair of accounts. A fee booked as its own transaction stays an expense,
which is what it is. See open decision 3.

## Choosing pairs

Candidates overlap: one debit can fit several credits and the other way round.
The matcher turns candidates into pairs in one deterministic pass per user:

1. **Rules first.** Pairs and flows set by rules are applied (in rule order).
   Their transactions leave the pool.
2. **Score** every remaining candidate pair.
3. **Sort** by confidence (desc), then date distance (asc), then debit
   `booked_on`, then the provider's order within the day (`raw` time or
   position), then transaction id. The same data always gives the same order.
4. **Take** pairs from the top. A pair whose debit or credit was already taken
   is skipped.
5. **Accept or ask.** A taken pair is **auto-accepted** when its confidence is
   at or above the threshold (default **0.85**) **and** it is unambiguous:
   - no other candidate for the same debit or credit is within **0.10** of its
     confidence, or
   - the close competitors are **twins**: same two accounts, same amount, same
     dates, same counterparty and description, same confidence. Twins are interchangeable (any assignment gives
     the same balances and the same month), so the order of step 3 decides.

   Otherwise it becomes a `suggestion` below the threshold and goes to the
   review queue, with its competitors shown as alternatives.
6. **Below 0.50** a pair is not suggested at all; both sides keep their default
   flows.
7. **In transit.** A debit left unpaired whose `counterparty_iban` is the IBAN
   of one of your synced accounts becomes an in-transit transfer to that
   account (confidence 0.90). A later sync that brings the credit replaces it
   with a pair. Past the date window (+5 days) with no credit, it goes to the
   queue as "arrival not seen".
8. **External own accounts.** A debit left unpaired whose `counterparty_iban`
   is the IBAN of a declared external own account becomes a transfer to it
   (confidence 0.95, auto-accepted).

Greedy assignment, not an optimal matching: at one person's volume (a few
thousand transactions a year, a handful of transfers a week) the difference
never shows, and greedy is easy to explain in the review screen ("picked
because same day and the IBAN matches").

### Auto-accepted is not hidden

An auto-accepted pair is a `suggestion` row with confidence above the
threshold, so it counts in the month (spec 01). The transaction list marks it
("transfer · auto") and one tap undoes it.

## The review queue

One list of things the matcher could not settle. Each item asks one question
with both sides shown side by side (account, date, amount, description,
counterparty) and the reason for the doubt.

| Item | Question | Answers |
|---|---|---|
| **Suggested pair** | "Is this a transfer from BPI to Wise?" | Yes · No · It is another one (pick from the alternatives) |
| **Ambiguous** | "Which of these is the other side?" | One of the candidates · None |
| **Arrival not seen** | "500 left BPI for ActivoBank on 3 Dec; nothing arrived." | Pick the credit · It went elsewhere (expense) · Wait longer |
| **Unknown own account** | "200 went to PT50…1234 with your name. Is that account yours?" | Yes, declare it (external own account) · No |
| **Payments that repeat** | "Looks like it repeats: add it to the plan?" ([01](01-domain.md#suggested-plan-items)) | Add to the plan · Not a plan item |

The unknown own account is raised when a debit has the user's own name as counterparty
but its IBAN belongs to no account Rahvo knows.

While an item is open, the transactions keep their default flows (a suggestion
under the threshold does not count): the month shows them as an expense and an
income, and the queue badge says it may change. That is the honest state.

### From answers to rules

VISION principle 4: ask once, then the answer becomes a rule.

Every answer is stored as a `user` row (the pair, the rejection, the new
external account). In addition, the answer screen shows the rule it would
create, in plain language, **checked by default**:

> ☑ From now on, money from **BPI** to **PT50…1234** is a transfer to **Wise EUR**.

The generated rule uses the conditions of spec 01:

- account = the debit's account, sign = negative;
- counterparty IBAN = the debit's `counterparty_iban`, when there is one;
  otherwise description matches a pattern built from the description with
  digits, dates and references stripped (the user can edit it before saving);
- action: **pair as transfer with** the credit's account (or the external own
  account).

A "No" answer offers the opposite rule ("payments from BPI to PT50…1234 are
never transfers": action set flow `expense`).

When a pair rule fires on a debit, the matcher looks for the credit **only on
that account**, with the usual amount and date checks. Found: a pair with
source `rule`. Not found yet: in transit to that account (or a transfer to it,
when it is external).

Rules are listed and editable with all others; deleting one removes every pair
it made and recomputes (spec 01).

### Saying it by hand

Some transfers are never suspected: a bank may leave its savings out of open
banking, and tell of them only in a description ("TRF P PoupeUp…", without an
IBAN). Nothing would ask about those, so the user can say it first:

- **Of one transaction.** "Between my accounts", on any transaction from the bank,
  asks which account is on the other side: a synced one or one kept by hand. The
  direction is not asked, since the amount says it: money out went *to* that
  account, money in came *from* it. It is kept as a `user` transfer, and offers the
  same "From now on…" rule an answer does.
- **From a question.** A pair question also offers "Another of my accounts…", for
  when the other side is none of the ones offered (savings kept by hand, say, and
  an unrelated deposit of the same amount days later). It opens the same panel, of
  the transaction every choice shares (with one choice, the one whose description
  names an account kept by hand, else the money out), and saving it says "no" to
  the pairs offered with it, so they don't come back.
- **Each choice its own account.** When the side that differs between the choices
  names an account kept by hand, that choice also offers "Went to Mealheiro…"
  ("Came from…" for money in): one deposit at a broker offered against two
  transfers out, "TRF P PoupeUp - Mealheiro" and "TRF P PoupeUp - Fundo de
  Emergencia", went to neither. It opens the same panel for that transfer, with
  the account chosen, and says "no" only to its own pairs.
- **The account named.** When the description, word for word, has the name of an
  account kept by hand, that account comes chosen; the longest such name wins, and
  none when two tie.
- **Of all like it.** A rule can be written from nothing: account, money in or out,
  what it is known by, and the account on the other side. Saving it recomputes the
  whole history and says how many transfers it matched.

A rule is about one direction. Savings that go both ways take two:

> money out of **Current** that says “**TRF P PoupeUp\***” is a transfer to **PoupeUp**
>
> money into **Current** that says “**TRF DE PoupeUp\***” is a transfer from **PoupeUp**

The words are looked for one after the other, as whole words, wherever they are in
the description. A `*` stands for anything, or for nothing: `PoupeUp*` also finds
"PoupeUpCarro".

## Undo and recompute

Principle 2: any pair can be undone or recomputed, and nothing is lost.

### Undoing a pair

| The pair came from | Undo does |
|---|---|
| `suggestion` (auto-accepted or not) | Stores a **rejection** for that exact debit/credit pair, as a `user` row. The matcher never proposes it again |
| `rule` | Asks: undo only this one (rejection, as above) or edit the rule |
| `user` | Deletes the user's pair. No rejection: the user may simply have picked the wrong side |

After an undo, both transactions return to their default flows, the queue
offers the remaining candidates for each side (if any), and the month is
recomputed.

A **rejection** is an interpretation row: `(debit_tx_id, credit_tx_id)`,
`source = user`. It can be removed like any other row (a "show rejected
pairs" view), which makes the pair eligible again.

### Recomputing

Triggers: a sync that inserted transactions, a new or changed account (IBAN,
kind, external own account), a rule created, edited or deleted, a user answer,
a threshold change, a new `matcher_version`.

Recompute is per user, in one database transaction:

1. Delete every `transfer` row with source `rule` or `suggestion`.
2. Keep every `user` row (pairs and rejections) untouched. The one thing worked out
   again is the other side of what was [said by hand](#saying-it-by-hand): the
   account is the user's word, the transaction found there is not.
3. Run the pass in [Choosing pairs](#choosing-pairs) over all candidates.
4. Insert the new rows; the month's projections recompute from them.

It always runs over the full history, not a window: the result must not
depend on the order in which syncs arrived, and a full pass is cheap at this
volume. (If it stops being cheap, an incremental pass must produce the same
rows as the full one; tests compare both.)

Because the result is recomputed, a pair can change when new data arrives:
a twin synced a day later can turn an auto-accepted pair into an ambiguous
one. That is correct (it *is* ambiguous now) and the queue says so. Only
`user` rows are stable by construction.

What is never lost: the record (insert-only), every user answer, every rule.
What may change: `rule` and `suggestion` rows, which are by definition derived.

## Examples

Accounts: **BPI** (EUR checking, PT50 …0001), **ActivoBank** (EUR checking,
PT50 …0002), **Wise EUR** and **Wise BRL** (two balances of one Wise profile),
**Wise Jar** (EUR, kind `savings`), **Caixa BR** (BRL checking in Brazil, not
synced: declared external own account).

### 1. The plain case

| Account | Date | Amount | Counterparty IBAN |
|---|---|---|---|
| BPI | 2 Dec | −500.00 | PT50 …0002 |
| ActivoBank | 2 Dec | +500.00 | PT50 …0001 |

Amount 0.40 + same day 0.20 + both IBANs 0.60 → 1.00. Auto-accepted. Neither
side counts in the month.

### 2. Two equal amounts on the same day, both transfers

| Account | Date | Amount | Counterparty IBAN |
|---|---|---|---|
| BPI | 5 Dec | −50.00 | (none) |
| BPI | 5 Dec | −50.00 | (none) |
| Wise EUR | 5 Dec | +50.00 | (none) |
| Wise EUR | 5 Dec | +50.00 | (none) |

Four candidate pairs, each 0.60 + own name 0.10 (Wise reports the sender's
name) = 0.70. All four are twins (same accounts, amount, dates). They are below
0.85, so two suggestions go to the queue as **one** item: "Two transfers of 50
from BPI to Wise EUR on 5 Dec?" One "Yes" confirms both; which debit pairs with
which credit follows the provider order and does not change any figure.

### 3. Two equal amounts on the same day, one is not a transfer

| Account | Date | Amount | Counterparty IBAN |
|---|---|---|---|
| BPI | 5 Dec | −50.00 | PT50 …9999 (a friend) |
| BPI | 5 Dec | −50.00 | (none) |
| Wise EUR | 5 Dec | +50.00 | (none) |

The friend's debit points elsewhere: 0.60 − 0.30 = 0.30, not a candidate. The
IBAN-less debit scores 0.60 with no close competitor, so it is suggested
(below 0.85, asked once): "Is this a transfer from BPI to Wise EUR?" Until
answered, the month shows 100 spent and 50 received. "Yes" creates the rule
"BPI to Wise EUR is a transfer"; next time such a debit scores 1.0.

Had neither debit carried an IBAN, both would score 0.60. They are not twins
(different descriptions and counterparties), so the pair is **ambiguous** and
the queue asks "Which of these is the other side of +50 on Wise?", showing
both debits.

### 4. The transfer that arrives days later

| Account | Date | Amount | Counterparty IBAN |
|---|---|---|---|
| BPI | Fri 27 Nov | −1 000.00 | PT50 …0002 |
| ActivoBank | Tue 1 Dec | +1 000.00 | PT50 …0001 |

- **Sync on 27 Nov:** only the debit exists. Its IBAN is ActivoBank's →
  in transit to ActivoBank, 0.90, counted as a transfer at once. The month
  does not show 1 000 spent, not even for a weekend.
- **Sync on 1 Dec:** the credit appears. Recompute pairs them: amount 0.40 +
  4 days 0.05 + both IBANs 0.60 → 1.00. The in-transit row is replaced by the
  pair.
- If the salary arrived on 28 Nov, the two sides fall in **different periods**.
  That changes nothing: a transfer counts nowhere. (Were ActivoBank a
  `savings` account, the saving would count in the debit's period, the one
  ending 27 Nov.)
- If nothing arrives by 2 Dec (+5 days), the queue asks "arrival not seen".

### 5. Across currencies

| Account | Date | Amount |
|---|---|---|
| Wise EUR | 8 Dec | −200.00 EUR |
| Wise BRL | 8 Dec | +1 236.40 BRL |

Both payloads carry the same conversion reference → 0.60, plus amount within
3 % of the reported rate 0.30, plus same day 0.20 → 1.00. Without the
reference (another provider), the score would be 0.50 and the pair would be
asked once, then ruled.

### 6. To an external own account

| Account | Date | Amount | Counterparty IBAN |
|---|---|---|---|
| Wise BRL | 10 Dec | −3 000.00 BRL | BR…7777 (Caixa BR) |

No credit can exist (Caixa BR is not synced). The IBAN is that of a declared
external own account → transfer to Caixa BR, 0.95, auto-accepted. Had Caixa BR
not been declared, the "unknown own account" question would be asked if the
counterparty name is the user's; otherwise it stays an expense.

### 7. Undo

The user opens example 1's pair and taps **Not a transfer**. A rejection
`(BPI −500, ActivoBank +500)` is stored; both sides return to expense and
income; the month shows 500 spent and 500 received. On every later recompute
that pair is skipped. If the user changes their mind, removing the rejection
from "rejected pairs" brings back the auto-accepted pair on the next pass.

## As built

What the matcher (`crates/domain/src/transfer/`) and its storage
(`crates/api/src/transfers.rs`, `migrations/0009_transfers.sql`) settle where
the text above leaves room. The queue and the rules are below, on their own.

- **Where the money can't be seen.** A debit to an own account is *in transit*
  only when that account would show it: synced, tracked, and with a history that
  reaches that day. Otherwise (kept by hand, untracked, no longer shared, of a
  removed connection, or older than the bank's history) it is a one-sided
  transfer to it, at 0.95. The same holds for money in: a credit from an own
  account that can't show its debit.
- **A rejection reaches the one-sided case.** After "not a transfer" on a pair,
  neither side becomes in transit to the other's account; they are expense and
  income, as example 7 says. A one-sided transfer is rejected by its transaction
  and its account.
- **What is linked to the plan stays there.** A transaction the user or a rule
  linked to a plan item is not matched, unless the item is a saving.
- **References** are the `entry_reference` (only between accounts of one
  connection), the `reference_number` and the exchange's
  `contract_identification`, when they have six characters or more and a digit.
- **Own names:** the name in the profile. More than one is not there yet.
- **Order within a day:** the time Rahvo first had the transaction, then its id.
  The provider's own order is not stored.
- **When it runs:** after every sync, and with every change to a transaction, an
  account or the name. The server does it by itself for whoever a new
  `matcher_version`, new reference rates or a day gone by (with money in
  transit) leaves out of date.
- **Undoing** goes by transaction, since the rows are written again each time:
  `DELETE /api/transactions/{id}/transfer`, `GET /api/transfers/rejected` and
  `DELETE /api/transfers/rejected/{id}`.
- **An external own account** is an account kept by hand with an IBAN
  (`iban` in `POST /api/accounts`).

The review queue (`crates/api/src/review.rs`), the rules
(`crates/api/src/rules.rs`) and what they keep (`migrations/0011_review.sql`):

- **Questions are worked out when they are read**, by the same pass that matches,
  and only answers are stored. So a question goes away by itself when a sync
  settles it. An answer to one that is gone is refused (`question_gone`).
- **Routes:** `GET /api/review`, `POST /api/review/answers`, and
  `POST /api/review/undo` with what the answer said it wrote. Rules are
  `GET`/`POST /api/rules` and `PUT`/`DELETE /api/rules/{id}`.
- **Identical pairs are one question** ("are these 2 transfers…?"), and one
  answer covers them. A question shows at most five choices.
- **"Wait longer"** is five more days from the day it is answered. When money
  never arrived, the credits offered are those of the account it went to, within
  ±3 % of the amount.
- **"No" to an unknown IBAN** is kept for good and offers no rule. It is listed
  with the other rejections and can be taken back there.
- **What a rule goes by:** the counterparty's IBAN when there is one, else the
  description without its numbers, dates and month names, which the user can
  change before saving. It needs three letters or more.
- **What a rule does:** it applies before any score, to money out of its account or
  into it (`way`). "Is a transfer" looks for the other side in the account it names.
  Without one, a debit is in transit or one-sided, as above; a credit is one-sided,
  even from a synced account: the user said where it came from. "Never a transfer" stores nothing:
  it keeps the debit out of matching. A rule leaves alone what the user
  answered: their pairs, and a debit they said doesn't go to that account.
- **Undoing one a rule matched** offers "only this one" (a rejection) or to edit
  the rule.
- **Order:** the rules apply in the order they were made. Changing the order is
  not there yet (#79).

What is said by hand (`migrations/0020_said_transfers.sql`):

- **Routes:** the answer `transfer` of `POST /api/review/answers`, so it is tried
  and undone like the others, and `GET /api/transactions/{id}/rule` for the rule to
  offer. Its `not_pairs`, each with the transaction on one side, are rejected with
  it (and undone with it), except one whose other side is in the account said.
- **The other side** is looked for before any rule, by the usual amount and dates,
  and joins when the bank brings it. While there is none, nothing is asked.
- **It is the last word.** It goes over an earlier "not a transfer", and over what
  the transaction was called or paid in the plan (a saving item stays).
- **Undoing one that a rule would match again** also rejects it for that rule.
- **The balance** of an account kept by hand moves with these transfers
  ([02](02-import.md#external-own-accounts)).

## Open decisions

For the operator to choose. Each has the default this spec assumes.

1. **Money in from an external own account.** Spec 01 made `debit_tx_id`
   required, so a credit *from* Caixa BR into Wise could not be a transfer.
   *Assumed, and built:* make the model symmetric (exactly one of `debit_tx_id` /
   `credit_tx_id` may be null when `counter_account_id` is set) and update
   spec 01. Alternative: treat such credits as income unless a rule sets flow
   `transfer`.
2. **"In transit" reusing `counter_account_id`.** *Assumed:* yes, as described.
   Alternative: a separate status column, at the cost of a second shape for the
   same idea.
3. **Same-currency fee tolerance.** *Assumed:* exact match only; fees taken in
   flight need a rule. Alternative: a small default tolerance (e.g. up to 1 %
   or 2.00), with the difference shown as a fee expense derived from the pair.
4. **Thresholds.** *Assumed:* auto-accept at 0.85, suggest from 0.50, ambiguity
   margin 0.10, date window −1/+5 days, cross-currency tolerance ±3 %. Per-user
   setting for the auto-accept threshold, or fixed?
5. **Rule from an answer checked by default.** *Assumed:* checked (principle 4).
   Alternative: unchecked, or create the rule only after the same answer twice.
6. **Pure recompute vs. sticky auto-accept.** *Assumed:* pure recompute, so a
   later twin can send an auto-accepted pair back to the queue. Alternative:
   an auto-accepted pair becomes stable after N days, at the cost of the result
   depending on sync order.
7. **Reference rates.** *Assumed:* ECB daily rates, fetched by the server and
   stored. Alternatives: no fallback (cross-currency pairs without a provider
   rate are always asked), or a configurable rate source.
8. **The user's own names.** *Assumed:* entered in the profile (one or more,
   e.g. with and without a middle name). Alternative: inferred from the account
   holder name the provider returns, when it returns one.
9. **Pending transactions.** *Assumed:* never matched. Alternative: show a
   pending credit as a likely arrival for an in-transit debit, without pairing
   it.
10. **Audit trail.** *Assumed:* none beyond the rows themselves (user rows and
    rejections persist; derived rows are reproducible). Alternative: an append-
    only log of interpretation changes ("auto-paired on 2 Dec, undone on 4 Dec")
    for the transaction detail screen.
11. **One debit, several credits** (a transfer split on arrival, or two debits
    joined). *Assumed:* out of scope; spec 01 allows a transaction in at most
    one transfer, so these stay unpaired and can be marked by hand as flow
    `transfer`.
