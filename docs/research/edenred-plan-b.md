# Edenred: a plan B without monthly work

Research for issue #121. What Rahvo can do for an Edenred Refeição card when the
app API it syncs from ([spec 10](../spec/10-edenred.md)) changes, is blocked or
is down, **without** anyone building an export every month. No code here: an
implementation, if any, gets an issue of its own.

## Resumo

- **Recomendação: não construir um import agora.** O plano B é *esperar e
  recuperar*: o Rahvo guarda tudo, marca o buraco, e quando a API volta (ou é
  corrigida numa release) o primeiro sync preenche o buraco com a lista da
  Edenred. A cadeia de saldos da spec 10 já diz se ficou tudo.
- **Uma peça pequena que vale fazer:** enquanto a conta está parada, o mês
  mostra-a como *desatualizada desde …*, e o plano conta o carregamento
  previsto, para o mês não parecer mais rico do que é.
- **Só se a pausa durar:** ler as notificações da Edenred (e-mail ou push) é a
  única fonte sem trabalho mensal, mas depende do que a Edenred envia, e isso só
  o operador sabe (perguntas no fim).
- **Não:** o banco não vê os movimentos do cartão (o carregamento vem do
  empregador para o cartão), e uma exportação mensal ninguém vai fazer.

## What is known and what isn't

Nothing below was tried on a real account for this report: the Edenred site and
app need a sign-in with 2FA, and the repository holds no real data. What spec 10
measured, and what stays open:

| Source | Known | Not known |
|---|---|---|
| App API (`movementList`) | Every movement with the balance after it; no paging on the card | How far back one answer goes: all history, or the last N |
| myedenred.pt | Lists movements after a 2FA sign-in | Whether it exports (CSV, PDF, Excel) |
| App | Same list | Whether it can share or export it; whether it sends push per movement |
| E-mail | Edenred e-mails the 2FA code | Whether it sends one per purchase, per top-up, or a monthly statement |
| The user's bank | — | Nothing to know: the employer loads the card, the user's bank never sees a meal card movement |

## The options

Cost is the work in Rahvo; fragility is how likely it breaks without anyone
touching it; monthly effort is what the user does each month.

### 1. Wait and backfill (recommended)

When the sync fails, spec 10 already keeps everything, records the failure
(`error` or `reauth_required`) and, on the next good sync, links the new answer
to the stored movements through the balance chain. If the answer reaches back
past the last stored movement, the outage leaves **no hole at all**. If it
doesn't, Rahvo records a gap with its dates and the amount it can't explain
(`previous balance + movements ≠ new balance`), so nothing is invented and the
total is still right.

- **Cost:** none beyond spec 10. A fix to the client, when the API changes, is a
  Rahvo release, as for any connector.
- **Fragility:** the same as the connector: it works once the API works again.
- **Monthly effort:** none.
- **Weak spot:** a permanent block. Then the account stops at the last sync
  date, which is honest but stale. Options 3 and 4 are for that case.
- **To check first:** the *how far back* unknown in spec 10. If one answer goes
  back months, an outage of weeks loses nothing.

### 2. Make a stale account visible in the month (small, worth doing)

While the account is not syncing, the month would otherwise show its last
balance as current and count no meal spending since. The fix is presentation,
not data:

- The account and the month say "Edenred: last synced on 3 Dec" (the banner
  spec 10 already has for `error`, carried to the month view).
- If the plan has the monthly top-up as an item, the item stays
  *expected* until a synced top-up matches it, as for any plan item. Nothing new.

- **Cost:** small, mostly in the app. **Fragility:** none. **Monthly effort:** none.

### 3. Read Edenred's notifications (only if a long outage happens)

If Edenred sends a message per movement, it can feed Rahvo with no monthly
work. Two shapes, depending on what exists:

- **E-mail per movement.** The user sets up, once, a forwarding rule to an
  address Rahvo reads (IMAP on a dedicated mailbox, or an inbound mail
  endpoint). Rahvo parses date, merchant and amount, and the balance if the
  e-mail has it. Cost: medium (Rahvo has no mail input today; it needs an IMAP
  credential sealed like a bank session, and a parser per template).
  Fragility: high; a new e-mail template breaks it silently, so it needs the
  same `changed` detection as the API.
- **Push on the phone.** Android can pass a notification's text to an
  automation app, which calls Rahvo's API with a token (the access tokens of
  #129 would need a write scope). iOS can't read another app's notifications, so
  this is Android only. Cost: medium (an ingest endpoint and a parser).
  Fragility: high, and it lives on the phone, outside the server.

Both produce rows like the manual import of spec 10 (`source: manual`-like,
deduplicated, voided by the synced movement when the API returns: open
decision 6 holds). **Not worth building before** an outage has actually lasted
long enough to matter, and before the operator confirms such messages exist.

### 4. Balance only

If, in a partial break, the balance still comes through and the movement list
doesn't, Rahvo could write one *unexplained difference* line per sync (old
balance → new balance). It keeps the totals right with no detail. In a full
break the balance is gone too, so this covers little. Cost: small. Keep it as
an idea; spec 10's gap already does the same at the next good sync.

### 5. A monthly export or pasted text (rejected)

Spec 10's *Plan B: manual import* and open decision 5. It needs someone to
sign in with 2FA, export or copy, and upload every month. The operator has said
nobody will. If the site turns out to have an export, it is still useful once,
to fill **history before the first sync**, not as a monthly routine; that is a
separate, optional feature.

## Comparison

| Option | Cost | Fragility | Monthly effort | Covers a permanent block |
|---|---|---|---|---|
| 1. Wait and backfill | none | as the connector | none | no |
| 2. Stale account visible | small | none | none | shows it, doesn't fill it |
| 3a. E-mail per movement | medium | high | none (one-time rule) | yes |
| 3b. Push on Android | medium | high | none (one-time setup) | yes, Android only |
| 4. Balance only | small | as the connector | none | no |
| 5. Monthly export | medium | medium | **yes** | yes |

## Recommendation

1. Keep **option 1** as the plan B: it is what spec 10 already does. Change
   spec 10's *Plan B* section to say so, and move the manual import to "history
   before the first sync, optional, later".
2. Build **option 2** with or right after the connector issues (#118 and the
   next ones). Open an issue for it.
3. Do **not** build option 3 now. Reopen it if the connector is down for more
   than a few weeks, and only for the channel the operator confirms exists.
4. Do not build option 5 as a monthly routine.

## Questions only the operator can answer

1. **E-mails.** Do you get an e-mail from Edenred for each purchase, each
   top-up, or once a month? If so, what does it contain (merchant, amount,
   balance)? Send one with the amounts and names changed, if you can.
2. **Push.** Does the Edenred app notify each purchase on the phone? Is the
   phone Android or iPhone?
3. **Export.** On myedenred.pt or in the app, is there a button to export or
   download movements (CSV, PDF)? How far back does it go?
4. **How far back the API goes.** When the connector runs on your card, does the
   first sync start at the card's first movement (`oldest.balance −
   oldest.amount = 0`)? This decides how long an outage can last with no loss.
5. **How long is too long.** Is an Edenred account that stops for two weeks and
   then fills itself acceptable? That is option 1's whole bet.
