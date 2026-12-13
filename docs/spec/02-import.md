# 02 — Import

How bank data gets into the record layer: connecting a bank through Enable
Banking, keeping the consent alive, and syncing accounts and transactions
without ever editing or duplicating what was imported. Terms come from
[01 — Domain](01-domain.md); where this document and 01 disagree, 01 wins until
it is changed.

Scope: Enable Banking (PSD2 open banking) for BPI, ActivoBank and Wise, plus
accounts and transactions kept by hand. Trading 212 and credit cards have their
own milestones ([ROADMAP](../ROADMAP.md)).

## Enable Banking in one paragraph

Enable Banking is an aggregator in front of the banks' PSD2 APIs. An
**application** (registered by whoever runs the instance) signs each API call
with its private key. A user picks a bank, Rahvo asks Enable Banking for an
authorisation URL, the user authenticates at the bank (SCA) and comes back with
a code; Rahvo exchanges the code for a **session**. The session lists the
accounts the user allowed and is valid until the consent's `valid_until`, at
most 180 days. With the session, Rahvo reads each account's details, balances
and transactions. Nothing in the session lets Rahvo move money: Rahvo uses
account information (AIS) only, never payment initiation.

Field and endpoint names below follow the Enable Banking API (`/aspsps`,
`/auth`, `/sessions`, `/accounts/{uid}/…`). The implementation checks them
against the API reference; if they differ, the behaviour described here still
holds.

## Connecting a bank

1. **Pick the bank.** The app lists institutions from `GET /aspsps` for the
   user's country (default: the instance's country, changeable). The list is
   cached for a day. Each entry carries its maximum consent length; Rahvo
   always asks for the maximum the bank allows, capped at 180 days.
2. **Start the authorisation.** `POST /auth` with the bank, the consent's
   `valid_until`, `psu_type: personal` and a `state`. The `state` is a random
   single-use value, stored server-side with the user id and an expiry of
   15 minutes; it is the only thing that ties the callback to the user.
3. **Authenticate at the bank.** The app opens the returned URL: a new tab on
   the web, the system browser on Android and desktop (not an embedded
   webview: banks block them and the user should see the bank's real address).
4. **Come back.** The bank redirects to Enable Banking, which redirects to the
   instance's callback, `https://<domain>/api/connections/callback?code=…&state=…`.
   The redirect URL must be registered in the Enable Banking application, so
   it is fixed per instance. The callback checks `state` (exists, not used,
   not expired, same user), then `POST /sessions` with the code. On Android and
   desktop the callback page hands control back to the app through a deep
   link; the server-side work is already done by then.
5. **Choose the accounts.** The session returns the accounts the user
   consented to. Rahvo creates a **connection** (`provider: enablebanking`,
   `status: active`, `consent_expires_at` = the session's `valid_until`) and
   shows the accounts with their name, IBAN and currency. Each is created as
   an **account**, `tracked: true` by default; the user can untrack any of
   them (untracked accounts are still synced, so a transfer to them is still a
   transfer). Kind defaults to `checking`, or `savings` when the bank says so;
   the user can change it, and should for a Wise Jar.
6. **First sync** starts at once (see [First sync](#first-sync)).

Failure at any step (the user cancels at the bank, the code is rejected, the
state expired) leaves no connection behind and shows the bank's reason when
there is one. Retrying starts again from step 2.

### Account identity across sessions

Enable Banking's account `uid` belongs to one session: after a renewal the
same bank account comes back with a new `uid`. Rahvo therefore never uses the
`uid` as `provider_account_id`. It uses, in order:

1. The account's `identification_hash` from Enable Banking (stable across
   sessions for the same account), when present.
2. Otherwise a hash of `(institution, IBAN or other account identifier,
   currency)`.

The current `uid` is stored on the account as an operational field, replaced
at each renewal.

## Consent and renewal

PSD2 consents end. Rahvo makes that visible early and makes renewing one tap
plus the bank's SCA, with no data lost and no account duplicated.

### Connection status

| Status | When |
|---|---|
| `active` | Consent valid for more than the warning period |
| `expiring` | Consent ends within the warning period (default 14 days) |
| `expired` | `consent_expires_at` has passed |
| `revoked` | The bank or Enable Banking reports the session as no longer authorised before its end (the user revoked it at the bank, or the bank reset it) |
| `error` | Syncs keep failing for another reason (see [Errors](#errors-and-limits)) |

Status is recomputed after every sync and once a day.

### Warning

- From `expiring` on, the app shows a banner on the month screen and on the
  accounts screen: "BPI access ends in 9 days. Renew." The banner cannot be
  dismissed for good, only snoozed for a day.
- A notification (Android, desktop) is sent at 14, 3 and 1 days before, and
  on the day it expires. Email is out of scope for M1.
- `expired` and `revoked` connections show their accounts with a "not syncing
  since <date>" mark. Their data stays; nothing is hidden or deleted.

### Renewal

Renewing is the [connection flow](#connecting-a-bank) again for the same
institution, started from the connection, so Rahvo knows which connection it
renews.

- The new session's accounts are matched to the connection's accounts by
  `provider_account_id`. A match updates the account's `uid`; history,
  annotations and rules stay attached because the account row is the same.
- An account in the new session with no match is offered as a new account.
  An account of the old connection missing from the new session is kept, with
  a "no longer shared" mark; it is not deleted.
- On success: `consent_expires_at` moves to the new `valid_until`, the status
  goes back to `active`, the old session is deleted at Enable Banking
  (`DELETE /sessions/{id}`), and a catch-up sync runs from the last synced
  date.
- Renewal is allowed at any time, not only when expiring.

### Gaps

If a consent lapsed and the bank no longer returns the oldest missing days at
renewal (many give 90 days without fresh SCA), the missing range is recorded
as a **gap** on the account: from, to, reason. The account and the month that
covers it say so ("no data from 3 to 20 March"), so a missing week is never
mistaken for a quiet one. Transactions can be added by hand for a gap only if
the operator chooses so ([Open](#open)).

### Removing a connection

The user can remove a connection: the session is deleted at Enable Banking,
the connection becomes `revoked` and its secrets are erased. Accounts and
transactions stay (they are the record). Deleting the imported data as well is
a separate, explicit action that also removes every annotation on it.

## Sync

### What one sync does

For each tracked or untracked account of a connection:

1. `GET /accounts/{uid}/balances`: store the reported balances (see
   [Balances](#balances)).
2. `GET /accounts/{uid}/transactions` for the sync window, following
   `continuation_key` until there is none.
3. Split what came back into **booked** and **pending** (`status` `BOOK` /
   `PDNG`).
4. Insert booked transactions with `INSERT … ON CONFLICT (account_id,
   provider_tx_id) DO NOTHING`. Insert only: a booked transaction already
   stored is never updated, even if the bank now reports it differently.
5. Replace the account's pending set with the new one (delete all, insert
   all, in one database transaction).
6. Record the run (see [Sync runs](#sync-runs)).

After the import commits, the interpretation layer recomputes for the new
transactions: rules, transfer matching ([03](03-transfers.md)) and periods
([04](04-month.md)). Import never waits for that, and never writes to it.

### Window

| Sync | `date_from` | `date_to` |
|---|---|---|
| First sync of an account | As far back as the bank allows: Rahvo asks for 730 days and takes what comes | Today |
| Regular sync | Last booked date seen on the account minus **10 days** of overlap | Today |
| Catch-up after a renewal | Last booked date minus 10 days, or as far back as the bank allows if the gap is longer | Today |

- The overlap catches transactions the bank books late with an earlier
  booking date. Idempotency makes the overlap free: rows already stored
  insert nothing.
- Windows always cover **whole days**. This matters for the deterministic id
  below.
- Many banks return long history only within minutes of the SCA. The first
  sync therefore runs right after the session is created, before the user
  finishes choosing account settings.

### First sync

The first sync of an account fetches the full window, then marks the account's
**history start**: the earliest booked date returned. Nothing before that date
is claimed to be known; balances before it are not shown.

### Frequency

- **Scheduled:** every connection is synced **4 times a day**, spread over the
  day with a per-connection random offset, so a hosted instance does not hit
  Enable Banking all at once.
- **On demand:** "Sync now" on a connection or on all of them. Limited to once
  every 15 minutes per connection.
- PSD2 limits unattended access (the user is not present) to **4 calls a day
  per account** at many banks. Scheduled syncs stay within that. On-demand
  syncs pass the user's IP to Enable Banking as present-user (PSU) headers, so
  the bank counts them as attended and they do not use the daily allowance.
  If a bank still answers with a rate-limit error, see below.

### Pending transactions

- Pending transactions live in their own table, `pending_transaction`, with
  the same fields as a transaction plus `seen_at`. They are not part of the
  record and are never annotated by the user (a rule may preview on them).
- Each sync replaces an account's pending set entirely. A pending that turns
  into a booked transaction simply disappears from the pending set and
  appears as a new booked row: banks often change the id, the description and
  sometimes the amount between the two, so Rahvo does not try to link them.
- The month shows pending transactions apart ("3 pending, −42.10") and counts
  them in **Free now** as an estimate, clearly marked as pending. (See
  [Open](#open).)

### Transaction id

`provider_tx_id` is chosen per transaction, in this order:

1. `entry_reference` from the bank, when present and not empty.
2. `transaction_id`, when present and not empty.
3. Otherwise a **deterministic hash**: SHA-256, hex, prefixed `h:`, over a
   canonical string of
   - the account id,
   - `booking_date`, `value_date`,
   - amount in minor units, with sign, and currency,
   - the counterparty IBAN and name, trimmed, lower-cased, inner whitespace
     collapsed,
   - the remittance information (description), normalised the same way,
   - an **occurrence index**: among transactions of the same response with
     the same values for all of the above, their position (0, 1, 2…).

The occurrence index keeps two identical coffees on the same day as two rows.
It is stable because windows cover whole days: a given day's identical
transactions always come back together, so the second coffee is always index 1.

Which rule produced the id is kept in the transaction's raw import metadata,
so a later change of rule can be migrated rather than guessed.

Known limit: if a bank changes a booked transaction's description after the
fact and gives no id, the hash changes and the transaction is inserted again.
Rahvo detects this as a **probable duplicate** (same account, booking date and
amount, the older row no longer returned by the bank inside a window that
should contain it) and puts it in the review queue. It never deletes either
row on its own: the user marks one as `ignored` (an interpretation, so it can
be undone).

### Idempotency

- `(account_id, provider_tx_id)` is unique ([01](01-domain.md)); running the
  same sync twice inserts nothing the second time.
- One sync per connection runs at a time (a lock per connection in Postgres).
  A sync requested while one runs is merged into it.
- A sync that fails half-way commits per account: accounts already imported
  stay imported, the rest are retried next time. A re-run is always safe.

### Balances

Bank-reported balances are facts from the provider, so they belong to the
record: each sync stores one row per reported balance type
(`balance_snapshot`: account, type, amount, currency, reference date,
fetched at). They are insert only.

They are used for two things:

- **Anchor.** History only reaches back to the history start, so the sum of
  transactions alone is not the balance. The displayed balance is derived as
  *latest reported balance* plus anything booked after its reference date;
  the balance at any earlier date is derived backwards from it.
- **Check.** When the derived balance and the reported one disagree after a
  sync, the account shows the difference ("Rahvo is 12.30 off from the bank")
  and opens the transactions around it. That is the clearest sign of a
  missing or duplicated transaction.

## Multi-currency

As in [01](01-domain.md): **one account, one currency**.

- **Wise.** Each currency balance of a Wise profile is its own account. If
  Enable Banking returns them as separate accounts, Rahvo creates one account
  each. If it returns one account with transactions in several currencies,
  Rahvo splits it: one Rahvo account per currency, all sharing the same
  `uid`, with `provider_account_id` = the account's id plus the currency.
- **Card payment in another currency** on a EUR account: the transaction is
  stored in the account's currency (what was actually debited). The original
  amount, currency and rate, when the bank reports them, are kept in `raw`
  and shown on the transaction. They play no part in totals.
- **Conversion between two Wise balances** is two transactions, one on each
  account, in different currencies; pairing them is a transfer
  ([03](03-transfers.md)).
- Rahvo stores no exchange rates in M1. Totals across currencies are a
  question for [04](04-month.md) (its open point on the cascade's currency).

## Accounts and transactions kept by hand

### External own accounts

An account of yours that Rahvo does not sync (a bank with no PSD2 access, an
account at a bank you have not connected yet) can be declared by hand:
name, kind, currency, optionally IBAN. It has no connection (`connection_id`
null). Its purpose is that money sent to it is a transfer or a saving, not an
expense ([01](01-domain.md)).

- It has no balance unless the user gives one. A declared balance is stored
  like a reported one (`balance_snapshot` with source `manual`, and a date),
  so the same derivation applies.
- If that bank is connected later, the user can **merge** the manual account
  into the synced one: annotations (transfer pairs pointing at it) move to
  the synced account; manual transactions on it stay, marked as from before
  the connection.

### Manual transactions

- Allowed on accounts kept by hand: date, amount, currency (the account's),
  description, optional counterparty.
- `source: manual`, `provider_tx_id` = a random id (`m:` + UUID).
- Not editable: the user can **void** one (soft delete, kept and shown as
  voided in its history) and write a new one ([01](01-domain.md)).
- They go through the same rules, transfer matching and month as imported
  ones.

## Credentials on a self-hosted instance

Two kinds of secret, kept differently:

| Secret | What | Where |
|---|---|---|
| **Application credentials** | Enable Banking application id and its private key (PEM) | Given to the server by the operator, outside the database |
| **Session data** | Each connection's Enable Banking `session_id` and account `uid`s | In Postgres, encrypted |

### Application credentials

- The operator registers an application at Enable Banking, with the redirect
  URL `https://<domain>/api/connections/callback`, and downloads the private
  key.
- The server reads them from configuration: `RAHVO_ENABLEBANKING_APP_ID` and
  `RAHVO_ENABLEBANKING_KEY_FILE` (a path to the PEM). The compose file mounts
  the key as a Docker secret (`/run/secrets/enablebanking.pem`); it is never
  baked into an image and never passed as an environment value itself.
- The key is read at start-up, kept in memory, and never logged, returned by
  the API or written to the database.
- `.gitignore` covers `*.pem`, `.env` and `secrets/`; the repository ships only
  `.env.example` with empty values. CI runs against Enable Banking's sandbox
  with keys held as CI secrets, or against a recorded fake.
- With no Enable Banking credentials configured, the instance still runs:
  connecting a bank is disabled and says why, manual accounts work.

### Session data

Envelope encryption: the values are encrypted with a **data key**, and the
data key is stored only in wrapped (encrypted) form.

- **Values.** Each secret value is encrypted with **AES-256-GCM** under the
  data key, with a fresh random nonce. The associated data binds each
  ciphertext to its row (table, column, id), so a value copied to another row
  does not decrypt.
- **Data key.** 32 random bytes, generated once per instance and stored in
  Postgres only in wrapped form, together with a key id. How it is wrapped is
  the [post-quantum choice](#post-quantum-protection) below. In the
  recommended option it is wrapped with AES-256-GCM (AES key wrap) under the
  **master key**, `RAHVO_SECRET_KEY`: 32 random bytes, given to the server as
  a file, like the PEM.
- **Rotation.** A key id is stored with each value. Rotating the master key
  rewraps only the data key, which is instant. Rotating the data key
  re-encrypts every value with a command, while old keys still decrypt until
  it finishes.
- Losing the master key loses the sessions, not the data: every connection
  has to be renewed, and all transactions remain.
- No API response ever includes a session id or `uid`. Logs redact them.

### Post-quantum protection

What a large quantum computer would break, and what it would not:

- **Symmetric encryption holds.** Grover's algorithm at best halves a
  symmetric key's strength, so AES-256 keeps about 128-bit security, which is
  out of reach. That is why NSA's CNSA 2.0 suite, the US government's
  post-quantum profile, keeps **AES-256** as its symmetric cipher.
  AES-128 would be the weak case. Rahvo uses only 256-bit keys.
- **Public-key cryptography breaks.** Shor's algorithm breaks RSA, ECDH and
  X25519. The risk is "harvest now, decrypt later": someone records
  ciphertext today and decrypts it once a quantum computer exists.
- **So a post-quantum scheme only matters where Rahvo uses public-key
  cryptography.** At-rest encryption as described above is all symmetric, and
  the master key never leaves the server.

Where Rahvo does use public-key cryptography:

| Where | Today | Post-quantum measure |
|---|---|---|
| TLS between the app and the server, and between the server and Enable Banking | X25519 key exchange | Hybrid key exchange **X25519MLKEM768** in `rustls` (with the `aws-lc-rs` provider, on by default in recent 0.23 releases; to confirm at implementation). Used only when the other side supports it, otherwise it falls back to classical. This is where "harvest now, decrypt later" is a real risk: the traffic carries the bank data and the session ids. |
| Backups of the database copied off the server, if Rahvo offers an encrypted backup command | Not specified yet | Encrypt to an **offline recipient key** with a hybrid KEM, ML-KEM-768 + X25519. The private key never touches the server, so a public-key scheme is needed, and it must be post-quantum because backups last for years. |
| Wrapping the data key on the server | AES-256-GCM under the master key | Optional: the hybrid KEM below |
| JWT that the server signs for Enable Banking (RS256, RSA) | RSA, chosen by Enable Banking | Not in Rahvo's hands. A forged JWT would need the private key, and it would let someone read data, not decrypt past traffic |

#### Hybrid KEM for the data key (option)

If the operator wants the data key itself wrapped with a post-quantum scheme:

1. The instance has a **hybrid key pair**: ML-KEM-768 (FIPS 203) plus X25519.
   The private part is the master-key file, holding a 64-byte ML-KEM seed and
   a 32-byte X25519 secret. The public part is stored in Postgres.
2. To wrap: encapsulate to both public keys, which gives two shared secrets
   and two ciphertexts. Combine them as in **X-Wing**
   (draft-connolly-cfrg-xwing-kem): SHA3-256 over both shared secrets, the
   X25519 ciphertext, the X25519 public key and a label. The result is the
   key-encryption key, which wraps the data key with AES-256-GCM. Stored: the
   ML-KEM ciphertext (1088 B), the X25519 ephemeral key (32 B) and the wrapped
   data key.
3. To unwrap at start-up: decapsulate both, combine and unwrap. The data key
   then stays in memory, as in the symmetric option.
4. The result stays secure if *either* ML-KEM or X25519 holds. That is the
   point of a hybrid: ML-KEM is new, X25519 is well studied.

Crates, all in Rust:

| Crate | Use | Maturity |
|---|---|---|
| `aws-lc-rs` (1.x) | ML-KEM-768, X25519, AES-256-GCM, HKDF, SHA3, in one library | Rust bindings to AWS-LC, the FIPS-validated library AWS maintains. Also the default crypto provider of `rustls`, so the TLS row above pulls it in anyway. Builds C code: it needs a C compiler and, on some targets, CMake |
| `ml-kem` (RustCrypto, 0.3) + `x25519-dalek` (3.x) + `x-wing` (0.1) | The same in pure Rust | `x25519-dalek` is long established. `ml-kem` is pre-1.0 and not independently audited. `x-wing` follows a draft that is not yet an RFC |

Recommended pick, if this option is chosen: **`aws-lc-rs`**, with the X-Wing
combiner written in Rahvo and tested against the draft's test vectors.

**What it protects beyond AES-256 alone: in practice, nothing for this use.**
The server needs the data key for every sync, so the private key of the
hybrid pair lives on the same server as the symmetric master key would. An
attacker who has the server has either one. An attacker who has only the
database has neither, and AES-256 already resists a quantum attacker. The
hybrid KEM only starts to protect something when the private key is kept
**somewhere else**, such as offline for backups, or in a separate process or
hardware module that the database alone cannot reach. That is why it is
recommended for backups and not required for the data key.

**What it costs:**

- **Complexity.** A key pair instead of one random file. A combiner that must
  be exactly right, because a wrong combiner silently loses the hybrid
  guarantee. Test vectors in CI. More to explain to self-hosters who rotate
  keys or restore backups.
- **Dependencies.** `aws-lc-rs` adds a C build step to the server. That is
  harmless in Docker, but heavier for anyone who builds from source. The
  pure-Rust path relies on pre-1.0 crates and a draft.
- **Performance.** Negligible. Encapsulating and decapsulating ML-KEM-768
  takes tens of microseconds, and the data key is unwrapped once at start-up,
  not once per value. Each wrapped key costs about 1.1 KB more, once per key
  rather than per value. A bank API call takes hundreds of milliseconds.

### Restricted mode

An Enable Banking application in production without a contract runs in
**restricted mode**: it can only reach accounts the application's owner has
linked and whitelisted in the Enable Banking control panel. That fits one
person running their own instance. A hosted instance with several users needs
a full production agreement with Enable Banking. Rahvo works the same in both;
only the operator's setup differs.

## Errors and limits

| What happens | What Rahvo does |
|---|---|
| Network error, timeout, 5xx | Retry the call up to 3 times with backoff (2 s, 10 s, 60 s), then fail this account for this run |
| 429 or the bank's rate-limit error | Stop calling that account until the next scheduled slot; no retry inside the run |
| Session expired, revoked or invalid (401/403 and Enable Banking's session errors) | Status `expired` if past `consent_expires_at`, else `revoked`. Stop syncing; prompt renewal |
| Bank under maintenance / unavailable | Like a network error, but do not count towards `error` status |
| A transaction that cannot be parsed | Store nothing for it, keep its raw JSON in the run's log, import the rest |
| The same failure on every sync for 24 h | Status `error`, with the last message shown on the connection |

A successful sync clears `error`.

### Sync runs

Every sync writes a `sync_run`: connection, account, trigger (scheduled,
on demand, first, renewal), window, start and end time, transactions received,
inserted and already known, pending count, and the error if any. Runs are kept
for 90 days. The connection screen shows the last runs, so "why is this
transaction missing?" can be answered from the app (VISION: every number
explains itself).

## Open

Decisions for the operator. Each has the option this spec assumes in bold; the
spec changes if another is chosen.

1. **Who holds the Enable Banking application.** **One application per
   instance, configured by the operator** (as above) — or each user brings
   their own application id and key, stored encrypted per user. The second
   lets several people share an instance in restricted mode, at the cost of
   every user registering at Enable Banking.
2. **Pending transactions in the month.** **Counted in Free now as an
   estimate, marked pending** — or shown only as a list, never counted until
   booked.
3. **Sync frequency.** **4 scheduled syncs a day** plus on demand every
   15 minutes — or fewer (2 a day) to leave room under banks' unattended
   limits.
4. **Warning period before consent ends.** **14 days**, with notifications at
   14, 3 and 1 days — or another period.
5. **Manual transactions on synced accounts.** **Not allowed**: synced
   accounts contain only what the bank reported — or allowed, marked manual,
   to fill a [gap](#gaps).
6. **Probable duplicates.** **Flag for review, never auto-ignore** — or
   auto-ignore the newer row above a confidence threshold, as for other
   suggestions.
7. **Bank-reported balances as anchor.** **Stored as record and used as the
   anchor for derived balances** — or balances derived from transactions only,
   with the reported balance used just as a check.
8. **Overlap of the regular sync window.** **10 days** — or longer for banks
   known to book late.
9. **Where the secret key lives.** **A file given to the server (Docker
   secret)** — or an environment variable, simpler but easier to leak through
   process listings and logs.
10. **Post-quantum protection** ([details](#post-quantum-protection)).
    **(a) AES-256-GCM envelope at rest, plus hybrid X25519MLKEM768 in TLS,
    plus a hybrid ML-KEM-768 + X25519 KEM for off-server backups** — or
    (b) as (a), and also wrap the data key with the hybrid KEM on the server,
    at the costs listed, with no practical gain while the key lives on the
    same server — or (c) AES-256-GCM only, with no post-quantum measure in
    TLS or backups.
