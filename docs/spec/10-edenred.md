# 10 — Meal card (Edenred Refeição)

How an **Edenred Refeição** card (Portuguese meal allowance) gets into Rahvo
and stays in sync. Edenred is not a bank: it is outside PSD2, so it isn't in
Enable Banking, and it has no public API. Rahvo uses the private API of
Edenred's Android app, as it was tested on a real account. Terms come from
[01 — Domain](01-domain.md). The import rules follow [02 — Import](02-import.md)
wherever this document says nothing else.

Mockups: [docs/design/edenred/](../design/edenred/).

## Resumo

- **Uma conexão por login Edenred**, `provider: edenred`, e **uma conta por
  cartão Refeição**. O setup é interativo e tem 3 passos: e-mail e senha, o
  código que a Edenred manda por e-mail, e o PIN. Ele termina com um
  `rememberMeToken`.
- **Guardados e cifrados** (`vault.rs`, colunas `…_sealed`): só o
  `rememberMeToken` e o PIN. **O e-mail fica guardado em texto simples** ao lado
  da conexão, para preencher o formulário de reautenticação (decisão 3). A senha
  fica só na memória do servidor enquanto o setup corre (10 min no máximo) e
  nunca vai para o banco.
- **Cada sync** troca `rememberMeToken` + PIN por um token de cerca de 1 h e lê
  os cartões e os movimentos. Se a Edenred pedir um código em vez de dar o
  token (`challengeId`), a conexão fica em **reautenticação necessária** e o
  sync para até o usuário refazer o setup.
- **Sem ID por movimento:** o ID é um hash de (cartão, data com milissegundos,
  valor, saldo depois). O saldo depois de cada movimento também serve de
  corrente: um elo quebrado mostra que falta história.
- **Operação:** 4 syncs por dia, nunca das 01:00 às 06:59 de Lisboa. 502, outros
  5xx e o 307 para a página de manutenção contam como transitórios e não
  alertam. Uma falha que dura 24 h aparece no app.
- **No mês:** o carregamento (4040) é rendimento, nunca transferência nem
  rendimento principal. A compra (4010) é despesa, e o MCC ajuda a categorizar.
- **Plano B: esperar e recuperar.** Não há exportação nem import manual. O
  próximo sync bom preenche o buraco pela cadeia de saldos; se a falha passar
  dos 60 movimentos que a API devolve, fica um gap (spec 02) com datas e valor.
  Enquanto não sincroniza, a conta e o mês mostram "última sincronização em …".

**Decisões em aberto** (em [Open](#open), com a opção assumida em negrito):
1 vale-refeição na cascata; 2 o tipo da conta; 4 quando o sync começa a contar
como falha; 5 import manual (fechada: não há); 6 linhas manuais numa conta
sincronizada; 7 cartões que não são
Refeição; 8 a categoria da Edenred como sinal; 9 o conector desligado por padrão na
instância. A 3 (guardar o e-mail para reautenticar) já foi decidida: **sim**.

**A descobrir antes de implementar:** se a paginação existe e o tamanho do PIN
(veja [Unknowns](#unknowns-and-how-to-find-out)). Já se sabe: uma resposta traz
no máximo 60 movimentos, e não há exportação.

## The Edenred app API

Everything below comes from a test on a real account (the issue #116 comment).
It is not documented by Edenred and may change without notice: see
[Risks](#risks). Examples are invented.

- **Base:** `https://www.myedenred.pt/edenred-customer/v2`.
- **Every request** carries the query
  `appVersion=4.2.9&appType=ANDROID&channel=MOBILE`, a JSON body, and, once
  signed in, the header `Authorization: <token>` (the bare token, **no
  `Bearer`**).
- The `appVersion` is a constant in the server's code, not a setting. When
  Edenred stops accepting it, a release changes it (see [Risks](#risks)).
- The **web sign-in** (channel `PORTAL`) asks for a 2FA code on every sign-in,
  so it can't run unattended. Rahvo uses only the `MOBILE` channel.

| Call | Body | Answer | Used in |
|---|---|---|---|
| `POST /authenticate/default` | `{userId: <e-mail>, password, rememberMe: true}` | `data.challengeId`; Edenred e-mails a code | Setup, step 1 |
| `POST /authenticate/default/challenge` | `{userId, password, rememberMe: true, authenticationMfaProcessId: <challengeId>, token: <code>}` | `data.token` | Setup, step 2 |
| `POST /protected/pin` (with `Authorization`) | `{userId: <e-mail>, password: <PIN>}` | `data.value`: the **`rememberMeToken`** | Setup, step 3 |
| `POST /authenticate/pin` | `{userId: <rememberMeToken>, password: <PIN>}` | `data.token`, or `data.challengeId` | Every sync |
| `GET /protected/card/list` | | `data[]`: `{id, number, status, product{name, productType}}` | Setup, every sync |
| `GET /protected/card/{id}/accountmovement` | | `data.account.availableBalance`, `data.movementList[]` | Every sync |

Notes from the test:

- Step 2 must run **in the same cookie session** as step 1. From another
  session Edenred answers 409 or 500.
- The token from `/authenticate/pin` is a JWT (HS256) **with no `exp`**. The
  server accepts it for about 1 h. Rahvo does not read it and does not keep it
  beyond one sync.
- `deviceId` is optional and Rahvo doesn't send it.
- Several `rememberMeToken`s live side by side: Rahvo's doesn't sign the phone
  app out, and the phone's doesn't sign Rahvo out. The test's token was still
  accepted every hour after 42 h.
- `/authenticate/pin/challenge` exists in the app. Rahvo doesn't use it: a
  challenge on a sync means "sign in again" ([Re-authentication](#re-authentication)).

## Connecting (setup)

Interactive, in three steps, from **Accounts → Add → Edenred**. Each step is one
call to Rahvo's API, and Rahvo's server makes the call to Edenred.

### The setup session

Steps 1–3 need the same Edenred cookie session, and steps 2 and 3 need the
e-mail and password again. The server therefore keeps, **in memory only**, a
*setup session*: an id given to the app, the cookie jar, the e-mail, the
password and the `challengeId`.

- It lives **10 minutes** from step 1, and is dropped at the end of step 3, on
  any error that ends the setup, or on cancel.
- It is never written to the database or a log. A server restart drops it, and
  the app says to start again.
- It belongs to the user who started it, like every row
  ([VISION](../VISION.md) principle 8). Another user's id is a 404.
- At most one setup session per user. A new step 1 replaces the old one.
- `POST /api/edenred/setup/{setup_id}/resend` runs step 1 again with what the
  session holds, in a new cookie jar, for a new code, and gives the session
  another 10 minutes. `DELETE /api/edenred/setup/{setup_id}` cancels it (204).
- Two steps of one session never run at once: the second gets 409
  `edenred_setup_busy`.

### Step 1: e-mail and password

`POST /api/edenred/setup` with `{email, password}` → Rahvo calls
`/authenticate/default`.

| Edenred answers | Rahvo answers | The app shows |
|---|---|---|
| `data.challengeId` | 200 `{setup_id, sent_to, expires_at}` | Step 2. `sent_to` is the e-mail, masked (`a•••@e•••.pt`) |
| Wrong e-mail or password (401 or 4xx with an error body) | 422 `edenred_credentials` | Both fields marked: "Edenred didn't accept this e-mail and password." |
| Account blocked or too many tries | 422 `edenred_locked` | "Edenred has blocked sign-in for now. Unblock it in the Edenred app or site, then try again." |
| 502, other 5xx, 307 to the maintenance page | 503 `edenred_unavailable` | "Edenred is in maintenance (usually 01:00–07:00). Try again later." Nothing is kept |
| A body Rahvo doesn't understand | 502 `edenred_changed` | "Edenred answered something Rahvo doesn't know. The app may have changed." The log has the answer's shape (its keys and the types of its values), never a value: an answer that isn't understood may still hold a token |

### Step 2: the code from the e-mail

`POST /api/edenred/setup/{setup_id}/code` with `{code}` → Rahvo calls
`/authenticate/default/challenge` with the stored e-mail, password and
`challengeId`, in the same cookie jar.

| Edenred answers | Rahvo answers | The app shows |
|---|---|---|
| `data.token` | 200 | Step 3 |
| Wrong code | 422 `edenred_code` | The field marked, "Wrong code. Check the latest Edenred e-mail." The session stays: the user can try again |
| Code expired | 422 `edenred_code_expired` | "This code has expired. Send a new one" (`…/resend`: step 1 again, without retyping, as the setup session still holds the e-mail and password) |
| 409 or 500 (the session was lost on Edenred's side) | 409 `edenred_setup_lost` | "The sign-in expired. Start again." Back to step 1 |
| Setup session gone (10 min, restart) | 404 `setup_not_found` | The same |
| 5xx, 307 | 503 `edenred_unavailable` | As in step 1. The session stays, to try again |

The code's length and how long it lasts are not known yet. The field takes
digits and doesn't enforce a length.

### Step 3: the PIN

`POST /api/edenred/setup/{setup_id}/pin` with `{pin}` → Rahvo calls
`/protected/pin` with the step 2 token. Then, before saving anything, it checks
the result end to end:

1. `/protected/pin` → `rememberMeToken`.
2. `/authenticate/pin` with `rememberMeToken` + PIN → a token. A
   `challengeId` here fails the setup (`edenred_pin_challenge`).
3. `/protected/card/list` → the cards.

Only then does it write the connection and one account per card, and start the
first sync. The PIN is the one the Edenred app asks for when it opens. The test
didn't show whether `/protected/pin` *sets* a PIN for this device or checks the
existing one ([Unknowns](#unknowns-and-how-to-find-out)), so the form says
"your Edenred app PIN".

| What happens | Rahvo answers | The app shows |
|---|---|---|
| All three calls work | 201 `{connection_id, accounts, unsupported}` | "Connected", the cards found, the first sync running. `unsupported` lists the other cards (product and last 4 digits), which get no account |
| Edenred refuses the PIN | 422 `edenred_pin` | The field marked, "Edenred didn't accept this PIN." The session stays |
| `challengeId` on `/authenticate/pin` | 422 `edenred_pin_challenge` | "Edenred asked for another code instead of signing in. Start again." The setup ends |
| No card of type `RESTAURANT` | 422 `edenred_no_card` | "This Edenred login has no meal card." Nothing saved |
| 5xx, 307 | 503 `edenred_unavailable` | As in step 1. The session stays |

### What is stored

| Stored | Where | Notes |
|---|---|---|
| The e-mail | `edenred_connections.email`, in plain text | To fill in the re-authentication form (decision 3). It isn't a secret, but it is personal data: it belongs to the user like every row, and `GET /api/connections` shows it only to them |
| `rememberMeToken` | `edenred_connections.remember_token_sealed` | Through `vault.rs`, listed in `SEALED_COLUMNS` |
| PIN | `edenred_connections.pin_sealed` | The same |
| Each card's `id` | `accounts.uid_sealed` | It opens the card's movements, so it is sealed like a bank account `uid`. `accounts.provider_account_id` is `edenred:` and a SHA-256 of it, which finds the card again without showing it |
| The card number, masked | `accounts.name` default, `raw` | Only the last 4 digits ("Refeição •••• 4821") |

The **password is not stored**. No API response or log has the token, the PIN
or a card id.

## Sync

### What one sync does

1. `POST /authenticate/pin` with `rememberMeToken` + PIN.
   - `data.token` → go on.
   - `data.challengeId` → status `reauth_required`; stop
     ([Re-authentication](#re-authentication)).
   - 401 or 403 → the same: Edenred no longer accepts the token. So is a 400,
     which may be how it says a PIN is wrong: a PIN is never tried twice.
2. `GET /protected/card/list`. A card that is new and is `RESTAURANT` becomes a
   new account, offered as in spec 02. A card that is gone is kept, marked "no
   longer on Edenred", never deleted. A card whose `status` says blocked or
   cancelled keeps syncing as long as Edenred returns movements.
3. For each tracked card, `GET /protected/card/{id}/accountmovement`:
   - store `availableBalance` as a `balance_snapshot` (type `available`);
   - turn each movement into a transaction
     ([Movements](#movements-to-transactions)) and insert it with
     `ON CONFLICT (account_id, provider_tx_id) DO NOTHING`;
   - check the balance chain ([The balance chain](#the-balance-chain)).
4. Record the `sync_run` (spec 02), with the number of movements received, the
   oldest and newest dates, and the chain check's result.

The token is kept in memory for this sync only. Every sync signs in again.

### Movements to transactions

| Edenred field | Example (invented) | Rahvo |
|---|---|---|
| `transactionDate` | `"2026-12-09T12:48:31.207+0000"` (UTC, milliseconds) | `booked_on` = the date **in Europe/Lisbon** (a purchase at 00:30 in Lisbon in summer is 23:30 UTC the day before; the Lisbon date is the one on the receipt). The full timestamp stays in `raw` |
| `transactionType` | `4010` purchase, `4040` top-up | Flow, below. Any other type: stored, flow left to the defaults, and the run logs the type so it can be named |
| `transactionName` | `"Compra: CANTINA DO BAIRRO 9999-999 VILA EXEMPLO"` | `description` as given. `counterparty_name` = the text after `Compra: ` with the trailing postcode and town removed (`CANTINA DO BAIRRO`) |
| `amount` | `-9.80` (signed) | `amount_minor` = −980, parsed as a decimal string, never as a float |
| `balance` | `117.30` | `raw`, and the chain check |
| `mcc` | `"5812"`; `"0"` on top-ups | `raw.movement.mcc` (the movement is kept as it came); `"0"` is treated as none |
| `category` | `{id, description: "Restauração"}` | `raw.movement.category` (open decision 8) |

Currency is always EUR. There are no pending movements: what the list returns is
booked.

### Transaction id

A movement has no id. `provider_tx_id` is `e:` followed by the hex SHA-256 of a
canonical string of:

- the card's `id` (not Rahvo's account id, so the id doesn't change if the
  account is merged with one kept by hand);
- `transactionDate` normalised to UTC with milliseconds
  (`2026-12-09T12:48:31.207Z`);
- `amount` in minor units, with sign;
- `balance` in minor units.

Two identical lunches on one day still get different ids: their times differ,
and so do their balances after. A key can only repeat if Edenred reports two
movements with the same millisecond, amount and balance, which a balance chain
can't produce, so there is no occurrence index (unlike spec 02's hash).

Known limit: if Edenred ever rewrites a past movement's time, amount or balance,
its id changes and it is inserted again. The chain check then fails, and spec
02's **probable duplicate** review handles it (same account, date and amount, the
older row no longer returned).

### The balance chain

Each movement carries the balance after it, so, ordered by time,
`previous.balance + amount = balance` must hold. This gives Rahvo what a bank
gives with its reported balance, movement by movement:

- **Inside one answer**, a broken link means Edenred left something out. The
  run records it, and the account shows "a movement is missing between 3 and
  5 Dec", like spec 02's reconciliation.
- **Between syncs**, the oldest movement of a new answer must link to a movement
  already stored, or to the newest one. If the answer starts after the newest
  stored movement and doesn't link to it, history fell out of the window between
  two syncs: Rahvo records a **gap** (spec 02) from the newest stored date to the
  oldest returned one, with the amount it can't explain
  ([Plan B](#plan-b-wait-and-backfill)). Nothing fills it later.
- **At the first sync**, `oldest.balance − oldest.amount` is the balance before
  history starts. Zero means Rahvo has the card from its first movement.
  Anything else means older history exists, and it is cut. The account's
  **history start** is the oldest date returned, and nothing earlier is claimed.
- `availableBalance` must equal the newest movement's `balance`. If not, the
  account shows the difference, as spec 02 does.

### History and paging

The card endpoint is called **without paging parameters**. `startDate`,
`endDate`, `limit` and `offset` exist only on the Creche and Estudante wallets.
**One answer holds at most 60 movements**, the newest ones: about 1 to 2
months of use. The first sync doesn't reach the card's first movement, so
history starts at the oldest of those 60, and nothing earlier is claimed.

- Rahvo keeps what it saw. 4 syncs a day are far more than a meal card's
  movements need to stay inside the 60, so while syncs work nothing falls out.
  The chain check says so if it does.
- An outage loses nothing while fewer than 60 movements happen in it; a longer
  one leaves a gap ([Plan B](#plan-b-wait-and-backfill)).
- History before the first sync can't be had: there is no export.
- **If a paging parameter turns up later** (found by testing, or added by an app
  release), the first sync follows it, and the rest stays the same.

### Frequency and the maintenance window

- **Scheduled: 4 times a day**, like a bank (spec 02), with a per-connection
  random offset, **between 07:00 and 00:59 Europe/Lisbon**. No scheduled sync
  starts from 01:00 to 06:59, when Edenred answers 502 every night. The window
  is a constant in code, in Lisbon time, so it follows summer time.
- **Sync now**: allowed at any hour, once every 15 minutes per connection. Inside
  the window the app warns first: "Edenred is usually in maintenance until 07:00."
- The token lasts about 1 h and every sync signs in again. Four sign-ins a day
  is fewer than the phone app makes.

## Errors and status

| What happens | Kind | What Rahvo does |
|---|---|---|
| 502 or other 5xx, timeout, network error | Transient | Retry as spec 02 (2 s, 10 s, 60 s), then end this run. No alert |
| 307 to `maintenance-page.edenred.com` | Transient | Don't follow the redirect. End the run as `maintenance`. No retry inside the run. No alert |
| 403, 404 or 410 on one card's movements, signed in | The card | Its run ends as `card_refused` (a blocked or cancelled card); the other cards and the connection go on |
| 429 | Too many calls | End the run as `rate_limited`; the next scheduled sync tries again. Counts towards `error` |
| `challengeId` on `/authenticate/pin`, 400, 401, 403 | Needs the user | Status `reauth_required`. Scheduled syncs stop |
| A body Rahvo can't parse, or an unknown required field missing | Changed | End the run as `edenred_changed`; the answer's shape (its keys and the types of its values, never a value) goes to the server's log |
| One movement that can't be parsed | | Store nothing for it, keep its raw JSON in the run's log, import the rest (spec 02) |

Connection status:

| Status | When | The app shows |
|---|---|---|
| `active` | The last run worked, or the failures are transient and younger than 24 h | "Synced 12:00". During the window or a 307: "Edenred is in maintenance · next try 07:15" (no warning colour) |
| `reauth_required` | Edenred asks for the code again | A banner on the account and on Accounts: "Edenred asks you to sign in again", with a link to **Re-authenticate**. Notified once |
| `error` | **Every run failed for 24 h** (the window's hours don't count: a run that isn't scheduled doesn't fail), or `changed` on 3 runs in a row | A banner: "Rahvo can't sync Edenred since 16 Dec, 12:00", the last error in plain words, **Try now**, also on the month ([Plan B](#plan-b-wait-and-backfill)). Notified once |

- The maintenance redirect has been seen lasting about 36 h. It doesn't count
  towards `error` (open decision 4): the account says "in maintenance since
  …" and keeps trying with each scheduled sync.
- A successful run clears `error` and the banner.
- `reauth_required` and `error` keep everything: accounts, transactions, the
  sealed secrets (so "Try now" can work again without a new setup when the
  cause was on Edenred's side).

### Re-authentication

The setup again, started from the connection, so Rahvo knows which one it
renews:

- The same 3 steps. The e-mail field is filled in with the stored e-mail
  (decision 3); the password is typed again.
- At the end, the cards are matched by their `id` to the connection's accounts.
  A match keeps the account, and with it its history, rules and pairs.
- The new `rememberMeToken` and PIN replace the sealed ones, the status goes back
  to `active`, and a catch-up sync runs. The chain check says whether anything
  fell out while it was stopped.
- A login with no card of the connection is refused ("This is another Edenred
  login"), as spec 08 refuses a key of another Trading 212 account.

### Removing the connection

Erases the sealed token and PIN, and the e-mail. Accounts and transactions stay (spec 02).
Rahvo can't sign its `rememberMeToken` out at Edenred, because no call for that
is known. The screen says the token becomes useless without the PIN, which
Rahvo has erased.

## In the month

- **One account per card**, `provider: edenred`, currency EUR, `tracked` by
  default. Its kind is open decision 2 (assumed: a new kind `meal_card`, which
  behaves like `checking` everywhere except below).
- **A top-up (4040) is income from the employer.** Its flow is `income`, given by
  the import with source `rule`, from a built-in rule that can't be deleted, only
  overridden by the user. It is:
  - **never a transfer candidate** (spec 03): no account of the user's sends
    money to a meal card, so a top-up that matches a debit by amount and date is
    a coincidence, never a pair;
  - **never suggested as the main income** (spec 04), even though it recurs
    monthly from one payer. The user can still mark it as main income by hand.
- **A purchase (4010) is an expense**, variable by nature. It is unplanned
  unless it is linked to a variable plan item (a "Food" envelope, say).
- **Categories** (spec 05): the `mcc` is the existing **merchant category
  code** signal (0.50): MCC 5812 is restaurants, 5411 is supermarkets, and so
  on. Edenred's own `category.description` is a second signal only if decision 8
  says so. `counterparty_name` is what rules learn from.
- **The cascade** counts the top-up as income in its period, and the purchases
  as expenses (open decision 1). The meal card's balance is not money free to
  spend on anything, so the month says so where Free now is explained: "includes
  €87.05 on the meal card, only for food".
- **Net worth** (spec 09) counts the card's balance as an account.

## Plan B: wait and backfill

From the research in [edenred-plan-b](../research/edenred-plan-b.md). Edenred
has no export, on myedenred.pt or in the app, and sends no e-mail or push per
movement. The user's bank never sees the card. So there is **no manual import**:
when the API changes, Edenred blocks it or it is down, Rahvo keeps everything and
waits, and the next good sync fills the hole.

- **The next good sync backfills.** It reads the last 60 movements
  ([History and paging](#history-and-paging)) and links them to the stored ones
  through the [balance chain](#the-balance-chain). Nothing is lost as long as
  fewer than 60 movements happened since the last good sync: about a month for
  heavy use, often two (a lunch every working day is ~23 a month). A fix after
  an API change is a Rahvo release, which fits well inside that.
- **A longer outage leaves a gap.** The oldest returned movement doesn't link to
  the newest stored one. Rahvo records a **gap** (spec 02) from the newest stored
  date to the oldest returned one, with the amount it can't explain
  (`oldest.balance − oldest.amount − newest stored balance`). Nothing is
  invented, the balance is right, and the month says which days are missing.
- **The stale account is visible.** While the connection doesn't sync, the
  account and the month show "Edenred: last synced on 3 Dec" (the `error` banner
  of [Errors and status](#errors-and-status), carried to the month). Its last
  balance is not shown as if it were current.
- **Close to the limit, it says so.** About a month after the last good sync
  (30 days), the notice adds: "Older movements may start to drop out of the
  history." A plan item for the top-up stays *expected* until a synced top-up
  matches it, as any plan item.

## Risks

- **Unofficial API, terms of use.** Edenred offers no API. Rahvo calls the one
  its app uses, as the app does, with the user's own credentials, for the user's
  own data. Edenred's terms may forbid automated access. The connect screen says
  so plainly before the first step: "Rahvo signs in as the Edenred app does. Edenred
  doesn't offer this and may stop it." Each instance's operator and user decide
  whether to use it. The connector is **off by default** on an instance
  (`RAHVO_EDENRED_ENABLED=false`) and must be turned on by the operator (open
  decision 9). It also needs the master key (`RAHVO_SECRET_KEY_FILE`), which
  seals what it keeps.
- **It will change.** The `appVersion`, the paths, the fields and the sign-in may
  change with any app release. Rahvo detects it (`changed`), stops, keeps
  everything, and backfills once fixed ([Plan B](#plan-b-wait-and-backfill)). A fix is a Rahvo release. The `appVersion`
  sent is kept in one place in code, with the date it was last checked.
- **Keeping the PIN.** The PIN plus the `rememberMeToken` sign in to the Edenred
  account without the e-mail code: together they can see the balance and the
  movements, and whatever else the app can do with that token (the test didn't
  look for more). They are sealed like a bank session (`vault.rs`), never sent
  to the app, never logged. Anyone with the database **and** the data key has
  them, as with the bank sessions. The connect screen says what is kept and why.
  Removing the connection erases both.
- **Edenred blocks Rahvo.** It could refuse the `MOBILE` channel without the
  real app, rate-limit the server's address, or ask for the code on every
  sign-in. Each shows up as `reauth_required` (a challenge every time) or
  `error`. Rahvo doesn't try to get around it: no faking a device, no solving a
  challenge alone. The account stops syncing, keeps its history, and shows since
  when it is stale. If a re-authentication is challenged again on the next sync,
  the app says the connector no longer works.
- **The account gets locked.** Repeated failed PINs might lock the user's Edenred
  account. Rahvo never retries a refused PIN: one refusal goes to
  `reauth_required`.
- **Cookie session in memory.** A server restart in the middle of a setup loses
  it. The user starts again. Nothing is half-saved.

## Unknowns and how to find out

To check on a real account before or during the implementation. The results go
into this spec, without real data:

| Unknown | How to find out | If it turns out badly |
|---|---|---|
| How many movements the card endpoint returns, and how far back | **Known: at most 60, the newest.** The first sync doesn't reach the card's first movement | Cut history, as in [History and paging](#history-and-paging); an outage past 60 movements leaves a gap |
| Whether the card endpoint takes paging parameters | Call it with `startDate`/`endDate`, `limit`/`offset`, `page`/`size`, and compare the answers. Look at the app's traffic when scrolling down its movement list | None: Rahvo reads what one call gives |
| Whether `/protected/pin` sets a new PIN or checks the app's PIN, and its length | Run step 3 with a PIN different from the app's, then open the phone app | If it *sets* one, the form says "choose a PIN for Rahvo" instead |
| The 2FA code's length and validity | Read the Edenred e-mail; try a code after 5, 10 and 15 minutes | Only the wording of step 2 changes |
| Other movement types (refunds, reversals, fees) | Watch the run logs for types other than 4010 and 4040 | Name them in [Movements](#movements-to-transactions) |
| Whether the site or the app exports movements | **Known: neither does**, and Edenred sends no e-mail or push per movement | No manual import ([Plan B](#plan-b-wait-and-backfill)) |
| How long a `rememberMeToken` lives | Keep the test running; note when a challenge first appears | Short: re-authentication becomes routine, and the connector may not be worth keeping |

## Open

Decisions for the operator. The option this spec assumes is in bold.

1. **The meal card in the cascade.** **The top-up is income in the period and the
   purchases are expenses**, like any account (the issue's model), with a line
   saying how much of Free now is on the meal card. Or the meal card is a
   **pocket of its own**: top-ups and purchases count nowhere in the cascade (as
   on an investment account), and the month shows its balance apart. The second
   keeps Free now to money that can be spent on anything, but meal spending then
   fills no "Food" envelope.
2. **The account's kind.** **A new kind, `meal_card`**: it drives the built-in
   top-up rule, the exclusions above and its own group in Accounts. Or `checking`
   with `provider: edenred` deciding all of it, with no new kind.
3. **Keep the e-mail.** *Decided by the operator* (issue #118): **yes**, in plain
   text next to the connection (`edenred_connections.email`), to fill in the
   re-authentication form. It isn't a secret, but it is personal data. The
   password is still never stored.
4. **When it counts as failing.** **24 h of failed scheduled runs, not counting
   the window or the maintenance redirect.** Or count the maintenance redirect
   too, so a 36 h maintenance shows as `error` after 24 h.
5. **The import's format.** *Closed:* there is no manual import. Edenred has no
   export, and nobody copies movements by hand every month
   ([Plan B](#plan-b-wait-and-backfill)).
6. **Manual rows on a synced account.** **The synced movement voids a manual
   transaction the user wrote by hand that matches it** (same date and amount).
   Or both are kept and the user picks in Review.
7. **Cards that are not Refeição.** **Only `productType: RESTAURANT` becomes an
   account.** Others (Creche, Estudante, gift cards) are listed as "not supported
   yet". Or every card becomes an account, with paging done for the wallets that
   have it.
8. **Edenred's category as a signal.** **Not used**: only the MCC, which spec 05
   already maps. Or map `category.description` to built-in categories as a
   second signal, at 0.40.
9. **Off by default on an instance.** **The operator turns it on**
   (`RAHVO_EDENRED_ENABLED=true`), because it uses an unofficial API. Or it is on by
   default, like the other connectors, with the warning on the connect screen
   as the only gate.
