# Edenred: a plan B without monthly work

Research for issue #121. What Rahvo can do for an Edenred Refeição card when the
app API it syncs from ([spec 10](../spec/10-edenred.md)) changes, is blocked or
is down, **without** anyone building an export every month. No code here: an
implementation, if any, gets an issue of its own.

## Resumo

- **Plano B: esperar e recuperar.** O Rahvo guarda tudo e, quando a API volta
  (ou é corrigida numa release), o primeiro sync preenche o buraco com a lista
  da Edenred. A API devolve no máximo **60 movimentos**, uns 1 a 2 meses de uso:
  uma falha mais curta que isso completa-se sem perda; uma mais longa deixa um
  buraco registado, com datas e valor, e o saldo certo.
- **A fazer:** enquanto a conta está parada, o mês mostra-a como *desatualizada
  desde …*.
- **Descartado:** ler e-mails ou push (a Edenred não envia nenhum), exportação
  mensal (não existe), e o banco (não vê os movimentos do cartão).

## Decisions

The operator's answers to the questions of the first version of this report:

| Question | Answer | Consequence |
|---|---|---|
| Does Edenred e-mail each purchase, top-up, or a monthly statement? | No | No e-mail source: option 3 is dropped |
| Does the app push a notification per purchase? | No | No push source: option 3 is dropped |
| Is there an export on myedenred.pt or in the app? | No | No file to import: option 5 is dropped, and spec 10's open decision 5 has no export format to wait for |
| How far back does one API answer go? | At most **60 movements**; the first sync doesn't reach the card's first movement | Sets how long an outage can last with no loss (option 1) |
| Is an account that stops for a while and then fills itself acceptable? | Yes, including a recorded gap when the outage outlasts the 60 movements | Option 1 is the plan B |

## What else there is

- **The user's bank:** nothing. The employer loads the card; the user's bank
  never sees a meal card movement.
- **The balance alone**, in a partial break where the balance still comes
  through and the list doesn't: one *unexplained difference* per sync would keep
  the total right with no detail. In a full break the balance is gone too, and
  spec 10's gap does the same at the next good sync. Kept as an idea, not built.

## 1. Wait and backfill (the plan B)

When the sync fails, spec 10 already keeps everything, records the failure
(`error` or `reauth_required`) and, on the next good sync, links the new answer
to the stored movements through the balance chain.

**How long an outage fits.** One answer holds the last 60 movements. The outage
loses nothing as long as fewer than 60 movements happen between the last good
sync and the next one: the oldest of the 60 then links to a stored movement.

| Use of the card | Movements a month (invented) | Outage with no loss |
|---|---|---|
| Lunch every working day, 1 top-up | ~23 | ~2.5 months |
| Lunch and some groceries | ~35 | ~1.5 months |
| Several purchases a day | ~60 | ~1 month |

So: **about a month in any case, often two.** A fix to the client after an API
change is a Rahvo release, which fits well inside that.

**If the outage is longer**, the oldest returned movement doesn't link to the
newest stored one. Rahvo records a **gap** (spec 02) from the newest stored date
to the oldest returned one, with the amount it can't explain
(`balance before the oldest returned − newest stored balance`). Nothing is
invented, the balance is right, and the month says which days are missing.

- **Cost:** none beyond spec 10.
- **Fragility:** the same as the connector: it works once the API works again.
- **Monthly effort:** none.
- **Weak spot:** a permanent block. The account stops at the last sync date,
  honest but stale, which option 2 makes visible.

## 2. Make a stale account visible in the month (to build)

While the account is not syncing, the month would otherwise show its last
balance as current and count no meal spending since. The fix is presentation,
not data:

- The account and the month say "Edenred: last synced on 3 Dec" (the banner
  spec 10 already has for `error`, carried to the month view).
- If the plan has the monthly top-up as an item, the item stays *expected* until
  a synced top-up matches it, as for any plan item. Nothing new.
- Worth adding: when the outage gets close to the 60-movement limit (say, a
  month since the last sync), the banner says that movements may start to be
  lost from the history.

- **Cost:** small, mostly in the app. **Fragility:** none. **Monthly effort:** none.

## Dropped

- **3. Edenred's e-mails or push notifications:** Edenred sends neither.
- **5. A monthly export or pasted text** (spec 10's *Plan B: manual import*):
  there is no export, and nobody will copy movements by hand every month.

## Recommendation

1. **Option 1** is the plan B. Update spec 10: replace *Plan B: manual import*
   with "wait and backfill", note the 60-movement limit in *History and paging*
   and *Unknowns*, and close open decision 5 (no import).
2. Open an issue for **option 2**, to build with or right after the connector
   issues (#118 and the next ones).
3. Nothing else.
