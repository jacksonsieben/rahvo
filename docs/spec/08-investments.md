# 08 — Investments (Trading 212)

How a Trading 212 account gets into Rahvo: what its public API lets Rahvo
read, where the API key is kept on a self-hosted instance, how money moving in
and out of the broker shows up in the month, and how Rahvo shows what the
account is worth. Terms come from [01 — Domain](01-domain.md); the import rules
follow [02 — Import](02-import.md) wherever this document says nothing else.

VISION draws the line: Rahvo shows **what the money moved and what it is
worth**, not investment performance. It reads; it never places an order.

## Summary

- **One connection per Trading 212 account** (Invest and Stocks ISA are
  separate accounts with separate keys), `provider: trading212`. The user
  pastes an API key and secret in the app; the server stores them encrypted
  (`vault.rs`, a `…_sealed` column) and never returns them.
- **One Rahvo account** per connection, kind `investment`, in the account's
  currency. Its transactions are the **cash movements**: deposits,
  withdrawals, fees, interest and dividends. Buys and sells are kept in the
  record, apart, not as transactions.
- **Deposits are savings, withdrawals count by where they land** (spec 03). A
  deposit fills saving plan items like a Wise Jar does; a withdrawal to an
  account that isn't for savings is taken from savings.
- **Dividends and interest are income on the investment account.** They do
  not count in the cascade, but they count in the account's **growth** and in
  **net worth**.
- **Market value is reported, not derived**: Trading 212's own figures,
  stored as snapshots in the record, in the account's currency. Refreshed with
  each history sync (4 a day) and when the app opens the account.

## The Trading 212 public API

Trading 212 offers a REST API, labelled **beta**, at
`https://live.trading212.com/api/v0` (real money) and
`https://demo.trading212.com/api/v0` (paper trading). It is enabled only for
**Invest** and **Stocks ISA** accounts; CFD accounts have none. Each account
reports in **one primary currency**: the API does not support multi-currency
accounts.

As with spec 02, names below follow the API reference at the time of writing.
The implementation checks them against it; the behaviour described here holds
if they move.

### Authentication

- The user generates an **API key and secret** in the Trading 212 app
  (settings → API). Each request sends them as HTTP Basic:
  `Authorization: Basic base64(<key>:<secret>)`.
- When generating a key the user picks its **permissions**. Rahvo needs only
  read scopes: `account`, `portfolio`, `history:orders`,
  `history:dividends`, `history:transactions`, `metadata`. It never needs
  order placement, and the connect screen says to leave it off.
- A key can be **restricted to IP addresses**. The self-hosting guide
  suggests restricting it to the instance's outgoing address.
- A key belongs to one account. Someone with an Invest and an ISA account
  makes two keys and two connections.

### What Rahvo reads

| Endpoint | What it gives | Rate limit (per account) | Rahvo uses it for |
|---|---|---|---|
| `GET /equity/account/summary` | `currency`, `cash` (`availableToTrade`, `inPies`, `reservedForOrders`), `investments` (`currentValue`, `totalCost`, `unrealizedProfitLoss`, `realizedProfitLoss`), `totalValue` | 1 / 5 s | The account's currency and value |
| `GET /equity/positions` | Per open position: `instrument` (`ticker`, `isin`, `name`, `currency`), `quantity`, `averagePricePaid` and `currentPrice` (instrument currency), `walletImpact` (`currentValue`, `totalCost`, `unrealizedProfitLoss`, `fxImpact`, in account currency), `createdAt` | 1 / 1 s | What it holds and what each holding is worth |
| `GET /equity/history/transactions` | `type` (`DEPOSIT`, `WITHDRAW`, `FEE`, `TRANSFER`, `INTEREST_ON_FREE_CASH`, `LENDING_INTEREST`), `amount`, `currency`, `dateTime`, `reference` | 20 / min, 50 a page | Cash movements → transactions |
| `GET /equity/history/dividends` | `amount` and `currency` (account currency), `grossAmountPerShare` (instrument currency), `quantity`, `ticker`, `instrument`, `type` (`ORDINARY`, `RETURN_OF_CAPITAL`, …), `paidOn`, `reference` | 20 / min, 50 a page | Dividends → transactions |
| `GET /equity/history/orders` | `order` (`id`, `side`, `status`, `ticker`, `quantity`, `filledValue`…) and `fill` (`id`, `price`, `quantity`, `filledAt`, `type`, `walletImpact` with `netValue`, `fxRate`, `realisedProfitLoss` and `taxes` such as `CURRENCY_CONVERSION_FEE`, `STAMP_DUTY`) | 20 / min, 50 a page | Buys and sells → fills, in the record |
| `GET /equity/metadata/instruments` | `ticker`, `isin`, `name`, `currencyCode`, `type` | 1 / 50 s | Names for tickers not currently held |

History endpoints page with `limit` (max 50) and `cursor`, following
`nextPagePath` until it is null. Responses carry `x-ratelimit-remaining` and
`x-ratelimit-reset`; Rahvo waits for the reset instead of retrying blindly.

Not used: order placement, pies (marked deprecated), and the CSV exports
(`POST /equity/history/exports`), which cover the same data in a slower,
asynchronous form. Decision 8: the exports are not used.

## Connecting

1. **Add a connection → Trading 212.** The app asks for the key, the secret,
   the environment (live, or demo for trying it out) and a label ("Trading 212
   ISA").
2. **Check the key.** The server calls `GET /equity/account/summary` and then
   one call per scope Rahvo needs. A 401 says the key or secret is wrong; a
   403 names the missing permission ("this key cannot read dividends: enable
   History → Dividends"). Nothing is stored until every check passes.
3. **Create.** A connection (`provider: trading212`, `institution: Trading
   212`, `status: active`, `consent_expires_at` as in [Key expiry](#key-expiry))
   and one account: kind `investment`, `currency` = the summary's `currency`,
   `provider_account_id` = the summary's `id`, `tracked: true`, no IBAN.
4. **First sync** runs at once.

### Key expiry

Decided (decision 9). Rahvo tries to learn when the key ends from what
Trading 212 gives with it: an expiry field or header in the responses to the
key check and to each sync, or an expiry carried in the key itself. The
implementation checks which, if any, the API offers.

- **Found:** it becomes the connection's `consent_expires_at`, and the
  connection goes through `expiring` with the same warnings as a bank consent
  (spec 02: banner, notifications at 14, 3 and 1 days and on the day).
  Replacing the key renews it.
- **Not found** (what the implementation found: neither the API's answers nor
  the key say it): the form asks for the date, optional, for people who gave
  the key an end date in Trading 212. With a date, `consent_expires_at` is the
  end of that day and the app warns from 14 days before; without one it stays
  null and no warning is shown. A 401 ends the connection ([Errors](#errors-and-limits)) and asks for a new
  key.

Replacing a key (the user revoked the old one, or wants other permissions) is
the same form, started from the connection; the account stays the same if the
summary's `id` matches, otherwise the new key is refused ("this key belongs to
another Trading 212 account").

Removing a connection erases its key and secret, as in spec 02; accounts,
transactions and snapshots stay.

## What goes into the record

### Transactions: the cash movements

Each item of the transactions and dividends history becomes one transaction on
the account, insert-only and idempotent like any other (spec 01):

| Trading 212 item | `amount_minor` | Default flow | Notes |
|---|---|---|---|
| `DEPOSIT` | + | `saving` once paired, else `income` | The credit side of a transfer from your bank ([below](#deposits-and-withdrawals)) |
| `WITHDRAW` | − | `transfer` once paired, else `expense` | The debit side of a transfer back to your bank |
| `TRANSFER` | ± | `transfer` | Between two Trading 212 accounts of yours (Invest ↔ ISA), paired like any transfer |
| `FEE` | − | `expense` | e.g. a card deposit fee |
| `INTEREST_ON_FREE_CASH`, `LENDING_INTEREST` | + | `income` | |
| Dividend (any `type`) | + | `income` | Description: instrument name and type ("Vanguard FTSE All-World · dividend") |

- `provider_tx_id` = the item's `reference`, prefixed by its kind
  (`tx:<reference>`, `div:<reference>`), so the two histories never collide.
- `booked_on` = the date part of `dateTime` / `paidOn`, in the instance's
  time zone. The full timestamp stays in `raw`.
- The amount is in the account's currency already (dividends: `amount`, not
  `amountInEuro`). An item whose `currency` differs from the account's is
  stored with the raw amount in `raw` and flagged for review; the API says
  this should not happen, and Rahvo does not guess a rate.
- Description and counterparty: Trading 212 gives neither for cash movements.
  Rahvo writes a fixed description per type ("Deposit", "Withdrawal",
  "Interest on cash") so rules can match on it.

### Fills: buys and sells, apart

A buy or sell moves money from cash into a holding or back, inside the same
account: nothing leaves you, so it is not a transaction and never appears in
the month. Rahvo still keeps it, because it explains the cash and the
holdings:

- **`investment_fill`**, record layer, insert-only, unique on
  `(account_id, provider_fill_id)`: account, fill id, order id, ticker, ISIN,
  side, quantity, price (instrument currency), `net_value_minor` (account
  currency, from `walletImpact.netValue`), FX rate, taxes and fees (as JSON),
  `filled_at`, `raw`.
- Only fills are stored. Orders that never filled (cancelled, rejected) are
  not.
- Corporate-action fills (`STOCK_SPLIT`, `SPIN_OFF`, …) are stored like the
  others with their `type`; they change quantities, not cash.

Taxes and fees inside a fill (stamp duty, the FX fee) are part of its net
value. They are not separate expenses (decision 5).

### Snapshots: what it is worth

Each value refresh stores, insert-only:

- **`balance_snapshot`** rows (the table spec 02 already has), one per type:
  `cash` (`availableToTrade + inPies + reservedForOrders`), `investments`
  (`investments.currentValue`) and `total` (`totalValue`), with the summary's
  `currency` and the fetch time as reference.
- **`position_snapshot`** rows, one per open position: account, ticker, ISIN,
  name, quantity, `current_price` (instrument currency, as a decimal string:
  prices have more than two decimals), `value_minor` and `cost_minor`
  (account currency, from `walletImpact`), instrument currency, `fetched_at`.

Market value cannot be derived from transactions: it is a fact Trading 212
reports, like a bank balance, so it is stored as one (principle 1). What is
derived from it, as everywhere else, is computed at read time: the account's
value on a date is the last snapshot at or before it.

Every refresh is kept for 90 days (about 4 a day, plus one each time the app
opens the account); older snapshots are thinned to one a day, the last of the
day (decision 7).

## Sync

### Two jobs

| Job | Calls | Default frequency |
|---|---|---|
| **History** | transactions, dividends, orders, each paged | 4 times a day, like the banks (spec 02), plus "Sync now" |
| **Value** | summary, positions | With each history sync (4 times a day), plus when the app opens the account or the investments screen (at most once a minute). Decided (decision 4) |

There is no PSD2 allowance to protect here: the only limits are the API's
rate limits, which one person's account stays far below. A hosted instance
spreads connections over the hour with a per-connection offset, as in spec 02.

### Window

- **First sync:** page back through each history to its end. At 50 items a
  page and 20 pages a minute, a few years of history takes a minute or two;
  the sync shows its progress.
- **Regular sync:** page from the newest item until a whole page is already
  known **and** it is more than 10 days older than the newest known item. The
  overlap catches late items, as in spec 02; idempotency makes it free.
- History start: the earliest item returned. Values before it are not shown.

### Reconciliation check

Spec 02's check (derived balance against reported balance) works on the
**cash** part:

> cash at a snapshot = cash at the previous snapshot + transactions booked
> between them + fills' `net_value_minor` between them

A difference shows on the account ("Rahvo is 3.10 off from Trading 212's
cash") and opens the movements around it. The value of the holdings is never
derived, so it is never checked.

## Deposits and withdrawals

Money into and out of Trading 212 is a transfer between your own accounts
([03](03-transfers.md)), matched by the same matcher, with the same rules and
the same review queue. Nothing new in the matcher; what is specific:

- **Deposit by bank transfer.** The bank side is a debit to an IBAN that is
  Trading 212's (often a collection account, not one of yours). The credit
  side is the `DEPOSIT`: same amount, a day or two later. Score: amount 0.40
  + date, and no IBAN on the Trading 212 side, so typically **0.55–0.60**,
  asked once. The answer becomes the usual rule ("money from BPI to PT50…9876
  is a transfer to Trading 212"), and the next deposit scores 1.0.
- **Deposit by card.** The bank side is a card payment to "Trading 212" with
  no IBAN. The rule from the first answer matches on the description.
  Trading 212 may charge a card fee: it arrives as its own `FEE`, so the
  amounts still match to the cent. If a provider ever deducts it from the
  amount instead, the pair needs the fee tolerance of spec 03, open decision 3.
- **Withdrawal.** The `WITHDRAW` is the debit side, the credit on your bank is
  the other. Same scoring, same rule.
- **Invest ↔ ISA** (`TRANSFER`): both sides are Trading 212 accounts of yours;
  amount and date pair them.

The **flow** follows spec 01: a transfer **into** an `investment` account is
`saving`. A deposit therefore fills a saving plan item ("Invest 300") and
counts on the cascade's Saving line once, on the bank side's booked date.

A **withdrawal** is a transfer **out of** an investment account. Its flow is
`transfer`. Decided (decision 2): it counts by where it lands.

- Into checking, or any account that is not of kind `savings` or `investment`:
  **taken from savings**. It lowers the Saving line by its amount, once, on the
  date it left Trading 212 (the debit side), so **Free now** rises. The Saving
  line can go below zero. A deposit and a withdrawal in the same month cancel
  out.
- Into a savings account such as a Wise Jar, or another investment account:
  counted nowhere. The money is still saved.

## The month

What reaches the cascade ([04](04-month.md)) from an investment account:

| Movement | Cascade |
|---|---|
| Deposit (paired) | Saving line, on the bank side's date. Fills saving items |
| Deposit not yet paired | The bank side is an expense until the queue answers (the honest state, spec 03, with the queue badge); the Trading 212 side counts nowhere, by the rule below |
| Withdrawal (paired) to an account that isn't for savings | Taken off the Saving line, on the date it left Trading 212 (decision 2) |
| Withdrawal (paired) to a savings or investment account | Nowhere (decision 2) |
| Withdrawal not yet paired | The bank side is income until the queue answers; the Trading 212 side counts nowhere |
| Dividends, interest | Nowhere; they count in the account's growth and in net worth (decision 3, [below](#growth-and-net-worth)) |
| Fees on the account | Nowhere; they reduce growth (decision 5) |
| Buys, sells, value changes | Never: they are not transactions |

In short, **the cascade sees an investment
account only through the money you move in and out.** Everything that happens inside
it shows on the account and on the investments screen.

To make that hold without a special case in the month, investment accounts
get a rule in the domain: income and expenses booked **on an account of kind
`investment`** do not enter Income received, Unplanned or Overrun. Transfers
to and from it follow spec 03 as usual.

`tracked` keeps its meaning: an untracked investment account is still synced
and still matched as a transfer side (spec 02, spec 03), so money to it is not
an expense, but its deposits do not fill the Saving line and its withdrawals
are not taken from savings (decision 10).

### Currency

- The account's currency is the Trading 212 primary currency, usually EUR.
  Holdings in USD or GBP are valued by Trading 212 in that currency
  (`walletImpact`); Rahvo stores no rate of its own for them.
- Deposits and withdrawals are in the account currency. When it differs from
  the bank's, the pair is cross-currency (spec 03: ±3 % of the reference rate)
  and the cascade follows spec 04's open point on its currency.

## What the app shows

- **Account screen** (like any account): value now (`total`), split into cash
  and investments, with the time of the last refresh ("as of 14:00"); the
  transactions (cash movements); the reconciliation check.
- **Holdings**: the positions of the latest snapshot: name, quantity, value,
  and cost, in the account currency, each opening its fills.
- **Money in, money out, growth**: net deposits, the value now, and the
  growth between them ([below](#growth-and-net-worth)). Whether to show
  Trading 212's own profit and loss as well is open decision 6.
- **Value over time**: a line from the daily snapshots, with net deposits
  under it, so the gap between the two lines is the growth. Nothing is
  interpolated before the history start or across a gap.

### Growth and net worth

Not built yet: they come with [09](09-net-worth.md). Decided (decision 3):
dividends and interest stay out of the cascade but
count in what the account has grown and in net worth. Both are derived at read
time, from transactions and snapshots; nothing is stored.

**Growth** of an investment account, from its history start to a date:

```
  Value on the date                    12 400     last snapshot (total)
− Net deposits                        −11 000     deposits − withdrawals (incl. Invest ↔ ISA)
= Growth                                1 400
    of which dividends and interest      +180     income on the account
    of which fees                         −12     FEE items on the account
    of which price and currency        +1 232     the rest
```

- Every line opens its transactions or snapshots (VISION: every number
  explains itself).
- A dividend that is then withdrawn still counts in growth: the withdrawal
  lowers net deposits by the same amount.
- Growth over a period (a month, a year) is growth at its end minus growth
  at its start. Before the history start there is nothing to compute.
- It is a difference of two facts, not a return: no percentage, no
  annualised rate, no time weighting (VISION's scope). How it is split is
  decided in [09](09-net-worth.md).

**Net worth** is specified in [09 — Net worth](09-net-worth.md). An investment
account enters it at its last `total` snapshot, so dividends and interest are
in it.

### As built

`crates/api/src/investments.rs` answers, read-only, for the user's own synced
investment accounts:

- **`GET /api/investments/{account}`**: the last value and its time, the cash
  check, what was put in and taken out, one value a week for the last 52 weeks,
  the holdings and the movements.
- **`GET /api/investments/{account}/holdings/{ticker}`**: a holding's fills and
  dividends. **`…/dividends?year=`**: the dividends of a year, by holding.

Where the text above leaves room:

- The line over time has a point a week: the last snapshot of that week. A week
  without one is a gap, and nothing is drawn before the first.
- **Put in** and **taken out** add up the account's `DEPOSIT`, `WITHDRAW` and
  `TRANSFER` items, paired or not.
- When the cash is off, the account lists what moved since it last matched, so
  the sum can be checked. The holdings' value is never part of it.
- The month says how much came in as dividends and interest on investment
  accounts and stayed there, beside Income received and never inside it.
- The value is all Rahvo shows next to what was put in: no growth until 09.

## Credentials on a self-hosted instance

Unlike the Enable Banking application, which belongs to the instance (spec 02),
a Trading 212 key belongs to **one user's** broker account. So it is stored per
connection, in the database, encrypted:

- `connections.credentials_sealed`: key and secret together, sealed with
  `vault.rs` (AES-256-GCM under the data key, associated data bound to the
  row), and listed in `SEALED_COLUMNS` so the data-key rotation covers it.
- The API never returns it. The connection screen shows the label, the
  environment, the date the key was added and the last 4 characters of the
  key, stored apart in clear so nothing has to be unsealed to show them.
- Logs redact the `Authorization` header and both values.
- Losing the master key loses the keys, not the data: each Trading 212
  connection asks for its key again.
- Outbound TLS to Trading 212 uses the same `rustls` setup as Enable Banking,
  hybrid X25519MLKEM768 when the server offers it.
- What the key can do is decided at Trading 212, not in Rahvo. Rahvo cannot
  see a key's permissions except by trying them, and it never tries order
  placement. A key with trading permission works, and the connect screen
  warns that it is more than Rahvo needs.

## Errors and limits

| What happens | What Rahvo does |
|---|---|
| 401 | Status `revoked` ("Trading 212 refused the key: it may have been deleted"). Stop syncing; ask for a new key |
| 403 on one endpoint | Status `error`, naming the missing permission. The other jobs keep running |
| 429 | Wait until `x-ratelimit-reset`, then continue the same run |
| 408, network error, 5xx | As in spec 02: 3 retries with backoff, then fail this run |
| An item that cannot be parsed | Store nothing for it, keep its JSON in the run's log, import the rest (spec 02) |
| The API changes shape (beta) | Same as unparseable items; the run's log says which field. Contract tests against a recorded fake catch it in CI |

Every run writes a `sync_run`, with the job (history or value), as in spec 02.

## Changes to other specs

When this spec is approved, these follow:

- **01:** `investment_fill` and `position_snapshot` in the record layer;
  `balance_snapshot` gains the types `cash`, `investments`, `total`; the
  investment-account rule in the month; a withdrawal from an investment
  account counts by where it lands (decision 2).
- **03:** untracked accounts as candidates (decision 10); no new signal.
- **04:** the cascade table gains the investment rows above.
- **09** ([net worth](09-net-worth.md)): uses the value and growth defined
  here.
- `vault.rs`: `connections.credentials_sealed` in `SEALED_COLUMNS`.

## Open decisions

For the operator to choose. Each has the default this spec assumes in bold;
the spec changes if another is chosen.

- **6. Trading 212's profit and loss.** **Not shown**: Rahvo shows value, net
  deposits and growth, all from the movements and the reported value — or
  also show Trading 212's own figures, per holding and for the account:
  `unrealizedProfitLoss` (value minus cost of what is still held) and
  `realizedProfitLoss` (gain or loss on what was sold), labelled "as reported
  by Trading 212". They answer another question than growth: they leave out
  dividends, interest, fees and cash, and they measure against the purchase
  price, not against the money you moved in, so the two numbers differ.
- **A and B** (net worth, and how growth is split) moved to
  [09 — Net worth](09-net-worth.md#open-decisions).

### Decided

1. **Where the key lives — decided:** per connection, in Postgres, sealed
   ([Credentials](#credentials-on-a-self-hosted-instance)).
2. **How a withdrawal counts in the month — decided:** by where it lands. To
   an account that isn't for savings, it is taken from savings: it lowers the
   Saving line and raises Free now. To a savings or investment account, it
   counts nowhere.
3. **Dividends and interest — decided:** not in the cascade; they count in
   the account's growth and in net worth
   ([Growth and net worth](#growth-and-net-worth)).
4. **Value refresh — decided:** with each history sync (4 a day) and when
   the app opens the account (at most once a minute).
5. **Fees — decided:** account fees (`FEE`) and fill taxes stay inside the
   account, out of the cascade; they reduce growth.
7. **Snapshot retention — decided:** every refresh for 90 days, then one a
   day.
8. **CSV exports — decided:** not used; the history endpoints are enough.
9. **Key expiry — decided:** taken from what Trading 212 gives with the key
   when it gives one, with spec 02's warnings; otherwise none, and a 401 ends
   the connection ([Key expiry](#key-expiry)).
10. **Untracked accounts in transfer matching — decided:** candidates, as
    spec 02 says; spec 03 is corrected.
11. **Demo environment — decided:** offered on the connect screen.
12. **Holdings detail — decided:** positions and fills per account.
