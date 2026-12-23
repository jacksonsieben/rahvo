# Investments: Trading 212 (issue #49)

## Resumo

Mockups do [spec 08](../../spec/08-investments.md): conectar uma conta da
Trading 212 com uma chave de API só de leitura, o que a conta tem e quanto vale,
os dividendos, e como um depósito aparece no mês. Celular e desktop, em inglês e
português (Brasil). Nenhum código do app.

- Investimentos ficam em **Contas**, num grupo próprio; não há sexto lugar na
  navegação.
- A chave é verificada antes de salvar: um 401 marca chave e segredo, um 403 diz
  qual permissão ligar. Uma chave que também envia ordens funciona, com aviso.
- O valor é o número da Trading 212, com a hora ("às 14:00"). O Rahvo não
  calcula ganho nem percentual: mostra o que entrou e saiu ao lado do que vale.
- Um depósito é poupança: preenche o item de poupança, uma vez, na data do
  banco. O dezembro aprovado fica igual: Livre agora €112,70.
- **Decisão 2, decidida no PR:** um saque da Trading 212 que cai na conta
  corrente (uma conta que não é poupança) é tirado da poupança: reduz a
  Poupança do mês e sobe o Livre agora (€250 em 17/12 → €362,70). Se cair numa
  poupança, como o Wise Jar, é uma transferência simples e nada muda.
- **Decisão 4, decidida no PR:** o valor atualiza 4 vezes ao dia, com a
  sincronização do histórico, e quando o app abre a conta. Não é de hora em
  hora nem a cada 15 minutos.
- **Decisão 9, decidida no PR:** a validade da chave vem da Trading 212 se ela
  informar; senão, o formulário pede uma data opcional, e o Rahvo avisa antes
  de vencer. A API da Trading 212 hoje não informa validade (veja
  [Key expiry](#key-expiry-what-the-trading-212-api-gives)), então o formulário
  pergunta.

**Para o operador escolher** (lado a lado em
[compare.html](compare.html)): 1 onde fica a chave, 3 dividendos na cascata,
5 taxas, 6 lucro e prejuízo, 7 retenção dos valores, 8 exportação CSV, 10 conta
não acompanhada, 11 ambiente demo, 12 detalhe dos ativos. Mais três questões de
design no fim deste README.

Open [index.html](index.html) in a browser: it links every state in English and
in Portuguese. The pill on each page switches the theme, the design notes and the
language. Open a page on a wide window (1100 px or more) for the desktop layout.

## The pages

| Page | State |
|---|---|
| `accounts.html` | Accounts, with an Investments group: Trading 212 Invest, €8,340.63 as of 14:00 |
| `add.html` | Add an account: a bank, Trading 212, or one kept by hand |
| `connect.html` | Connect: where to make the key, the six read-only permissions, key, secret, the key's end date (optional), real money or demo, a name |
| `connect-errors.html` | Trading 212 answered 403 for dividends: the form names *History → Dividends*. Nothing saved |
| `connect-wrong.html` | Trading 212 answered 401: key and secret both marked |
| `connected.html` | Key checked, with the warning that it can also place orders; the first sync, step by step |
| `portfolio.html` | The account: worth now, cash and invested, money in and out, value over time, holdings, December's cash movements, the connection |
| `holding.html` | Apple: quantity, price in dollars, value in euros, its buy with the FX fee inside, its dividends |
| `dividends.html` | Dividends and interest of 2026, by holding, and every payment |
| `off.html` | The cash check: Rahvo is €3.10 off, and the movements since the last match |
| `expiring.html` | A key with an end date given on the form, 14 days before it ends: a warning on the account, and the date on the connection |
| `revoked.html` | The key was deleted in Trading 212: syncing stops, everything stays, a new key fixes it |
| `replace.html` | Replace the key with one from another Trading 212 account: refused |
| `month.html` | December with Saving open: "Invest · to Trading 212" done 15 Dec, both sides of the deposit |
| `month-withdrawal.html` | The same December with €250 taken out of Trading 212 to Checking on 17 Dec: Saving €50.00, Free now €362.70, both sides of the withdrawal |
| `review.html` | The first deposit, asked once (score 0.58), with what "Yes" changes and the rule it makes |
| `compare.html` | The decisions of spec 08, with their alternatives side by side (anchors `#d1` … `#d12`); `#d2`, `#d4` and `#d9` show the decided ones, with their cases |

## The data

Invented, and it adds up as spec 08 stores it. Instrument names and ISINs are
public market data; the account, its key and every amount are made up.

- Holdings: VWRL €5,057.01, EIMI €1,728.68, AAPL €756.39, O €656.20 = invested
  €8,198.28. Cash €142.35. Worth €8,340.63.
- Put in €7,700.00 (€5,000 on 3 Feb, €1,700 on 2 Apr, €100 a month from March),
  taken out €250.00 on 20 Jul: €7,450.00 net.
- December: deposit €100 on 16 Dec (the bank side on 15 Dec), dividends €18.47
  and €2.21, interest €0.41: €21.09 that stays in Trading 212.
- The month is the approved December of [the month](../month/) and
  [by hand](../entry/): the plan's €300 of saving is Wise Jar €200 plus Invest
  €100. Free now stays €112.70.

## Decided here

- **A withdrawal counts by where it lands** (spec 08's decision 2, decided by
  the operator on PR #61; spec 08 is merged, so the decision is recorded here).
  - Out of Trading 212 into Checking, or any account that is not of kind
    `savings` or `investment`: **taken from savings**. It lowers the month's
    Saving line ("€250.00 taken from savings"), once, on the date it left
    Trading 212 (the debit side, as spec 03 counts a saving), so Free now
    rises: €112.70 → €362.70 in the example. A deposit and a withdrawal in the
    same month cancel out.
  - Into a savings account such as Wise Jar: **a plain transfer**, counted
    nowhere. The money is still saved.
  - On the account, a withdrawal to Checking reads "Taken from savings · to
    Checking".
- **The worth refreshes 4 times a day and on opening** (decision 4, decided by
  the operator on PR #61): with each history sync, and when the app opens the
  account, at most once a minute. Not every hour, not every 15 minutes. The
  connection says "4 times a day and when you open it · last 14:00".
- **The key's end date comes from Trading 212 if it gives one; otherwise it is
  an optional date on the form** (decision 9, decided by the operator on PR
  #61). With a date, it becomes the connection's `consent_expires_at`, and the
  account warns as spec 02 does for bank consents: 14, 3 and 1 days before, and
  on the day (`expiring.html`). Without one, no warning, and a refused key
  (401) ends the connection (`revoked.html`). Today the API gives no date (next
  section), so the form asks; if Trading 212 starts giving it, Rahvo takes it
  from there and the field goes away.

## Key expiry: what the Trading 212 API gives

Checked on 23 Dec 2026 against the [API reference](https://docs.trading212.com/api)
and the [help article on API keys](https://helpcentre.trading212.com/hc/en-us/articles/14584770928157).
**There is no way for Rahvo to learn when a key ends.**

- **No expiry is documented.** The help article covers making a key (a name,
  an IP restriction, the permissions), that the secret is shown only once, and
  deleting a key at any time. It says nothing about an end date or how long a
  key is valid.
- **No field or header carries it.** `GET /equity/account/summary` returns
  `id`, `currency`, `cash`, `investments` and `totalValue`; no endpoint
  describes the key itself. The only headers are the rate-limit ones
  (`x-ratelimit-limit`, `-period`, `-remaining`, `-reset`, `-used`).
- **The key is not a token Rahvo can read.** Authentication is HTTP Basic,
  key as the username and secret as the password. Nothing says the key encodes
  anything (it is not documented as a JWT).
- **The only signal is a 401** ("Bad API key"), which comes after the key has
  stopped working.

So the optional date on the form is what Rahvo has. Whether Trading 212 keys
can expire at all is not documented either. The implementation checks the API
again, and takes the date from it if one appears.

- **Investments live in Accounts**, after the bank connections; "Add" offers
  Trading 212 next to a bank and an account kept by hand.
- **The key is checked before anything is saved**, one call per permission, and
  the form lists the permissions to turn on with *Orders: execute* left off.
- **The secret is never shown again.** The connection shows the key's last 4
  characters, when it was added, real money or demo, and when each job last ran.
- **The worth is Trading 212's figure, with its time.** Cash, invested, total.
- **Money in, money out instead of performance**: put in, taken out, net, next to
  what it is worth and the cost of what it holds.
- **The value over time is the approved balance line** of the
  [charts page](../shell/charts.html), one cell a week, with net put in drawn
  under it and nothing before the history starts.
- **Buys and sells open from a holding.** They are never transactions and never
  in the month.
- **A deposit is saving**; the first one is asked in Review, and the answer
  becomes a rule.
- **The cash check is spec 02's reconciliation** on the cash part only.
- **Removing a connection keeps the account** and its history; only the key goes,
  and the screen says to delete it in Trading 212 too.

## Open decisions of spec 08

Decisions 2, 4 and 9 are decided (above) and no longer here. For the others, the screens
follow the option the spec assumes. [compare.html](compare.html)
shows the others next to it, on the same December.

| # | Decision | Assumed | Alternatives shown |
|---|---|---|---|
| 1 | Where the key lives | Per connection, sealed in the database | One key the operator sets in a server file |
| 3 | Dividends and interest in the cascade | Not while in the broker | Income when paid: Free now €133.79 |
| 7 | What is kept of the values | Every refresh for 90 days, then one a day | One a day from the start; keep everything. It changes no screen beyond what “Over time” can draw |
| 5 | Fees (a €0.70 card-deposit fee) | Inside the account | An expense in the month: Free now €112.00 |
| 6 | Profit and loss | Not shown | Trading 212's own figures, labelled as such |
| 8 | CSV exports | History through the API, page by page | Not drawn: it changes only the first-sync wording ("Asking Trading 212 for an export…") |
| 10 | An untracked investment account | Still a transfer side, as spec 02 says | An expense, as spec 03 says today |
| 11 | Demo environment | Offered on the form | A server setting |
| 12 | Holdings detail | Positions and fills | Only the total |

## Open questions about the design

- **A place of its own?** Investments stay inside Accounts. A sixth place in the
  navigation would give the value over time more room, at the cost of one more
  tab on the phone.
- **The value on the month?** The month shows only the deposit. Should it say
  anywhere what Trading 212 is worth, or is that only for the account?
- **One chart or two?** The value and net put in share one chart. They could be
  two rows instead.

## Rebuilding

The pages here are generated: the sources are in `design-src/investments/`.

```sh
python3 design-src/investments/build.py
```

It inlines every stylesheet and script, so each page opens on its own, and lists
the 18 pages it wrote. Edit the sources, then run it and commit both.
