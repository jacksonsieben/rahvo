# Credit cards (issue #48)

## Resumo

Mockups do [spec 07](../../spec/07-credit-cards.md) (rascunho): a conta do
cartão, a fatura (aberta, fechada, paga, paga em parte, vencida), as parcelas
(forma A, "LOJA 03/06", e forma B, a compra inteira que você parcela), o
pagamento da fatura na Revisão, e o cartão na tela do mês. Celular e desktop,
em inglês e português (Brasil). Só design, nada de código do app.

Onde o spec deixa uma decisão em aberto, a página mostra as opções lado a lado
numa caixa tracejada, com a que o spec assume marcada. Nada foi escolhido:
são 11 decisões do spec e uma (D1) que este design levanta, listadas abaixo
para o operador escolher.

Open [`index.html`](index.html) in a browser. It links to every state in
English and in Brazilian Portuguese.

## Open decisions

All of them are answered now, in [spec 07](../../spec/07-credit-cards.md#decided).
Two answers differ from what the spec assumed when these pages were drawn:

- **5:** a card payment with no card account is an expense for good, and
  nothing is asked. In `no-card.html` that is the second option, not the marked
  one.
- **D1:** each statement bills its instalment, as this design proposed.

| # | Decision | Options shown | Spec assumes | Page |
|---|---|---|---|---|
| 1 | Instalments in the month | (a) each in its statement's month · (b) the whole on the purchase day · (c) chosen per purchase | a | `month-instalments.html` |
| 2 | Which date puts a card purchase in a month | purchase date · booking date | purchase date | `closed.html` |
| 3 | Which line an instalment counts on | Fixed · the item's own line | Fixed | `month.html` |
| 4 | Spotting shape B | you mark it · Rahvo suggests it from the bank's statement balance | you mark it | `split.html` |
| 5 | A card payment with no card account | ask "Add the card?" · an expense for good | ask; **decided: an expense for good** | `no-card.html` |
| 6 | Date window for a card payment | −1/+5 · up to +10 for credits on a card | −1/+5 | `payment.html` |
| 7 | Card signals in the matcher | "paid from" 0.20 + "equals a statement" 0.20 · none | the two signals | `payment.html` |
| 8 | Revolving credit | supported, the rest rolls over · only a flag | supported | `partial.html` |
| 9 | What BPI and ActivoBank share | to be checked; a synced card and one by hand are both drawn | — | `accounts.html` |
| 10 | Two cards on one statement | one account per statement · one per card, shared statement | one account | `card.html` |
| 11 | A card kept by hand | each purchase or each statement · only each purchase | both | `card-new.html` |
| D1 | Shape B on the statement (raised here) | each statement bills its instalment · the whole purchase where it was made | the whole purchase (as written); **decided: each statement bills its instalment** | `instalments.html` |

D1: spec 07 keeps a shape B purchase in full on the statement it was made in.
The bank, though, asks for one instalment a statement, so for six months the
statement total differs from the bank's, and "equals the statement total"
(decision 7) fails. This design proposes billing the instalment on each
statement, with the purchase folded into its plan. Both are drawn.

## What is decided here

- A card is an account in a section of its own on Accounts. What you owe shows
  with a minus and is never added to what you have; the limit is drawn as a
  row of cells, never counted.
- The card screen: what you owe, closing and due day, then the statement in
  focus (the open one, or the closed one until it is paid), the other
  statement, and the instalments.
- A statement explains its total: purchases, instalments billed, refunds and
  what was left unpaid, then payments and what is left. Lines are grouped by
  purchase day.
- A difference with the bank is said ("Rahvo is €12.40 off") and leads to
  moving that statement's closing date, the usual cause. In the example the
  bank closed on Monday 28 Dec instead of Sunday 27 Dec.
- The shapes of the month carry over: ▲ envelope, ◔ not in the plan,
  ■ instalment, ● refund, ▬ payment. An instalment plan gets one cell each:
  ■ billed, ◗ on the open statement, ○ to come.
- The month gets no new line. One signal says the card is already counted;
  the Fixed detail lists the instalments and next month's commitment.
- Forms follow `entry/`. Here they sit on the page beside the decision they
  depend on; in the app they open in the sheet, panel or modal of `entry/`.

## Pages

| Page | State |
|---|---|
| `accounts.html` | Accounts, with a Credit cards section: a synced card and one kept by hand |
| `card-new.html` | New card kept by hand (decision 11) |
| `card.html` | The card on 18 Dec: December's statement open (decision 10) |
| `closed.html` | 29 Dec: December's statement closed, €12.40 off from the bank (decision 2) |
| `paid.html` | 9 Jan: paid from checking, paired on its own |
| `partial.html` | 11 Jan: partly paid, the rest rolls over (decision 8) |
| `overdue.html` | 12 Jan: no payment reached the card |
| `closing-date.html` | Move one statement's closing date |
| `instalments.html` | An instalment plan: the laptop, €600 in 6 (D1) |
| `split.html` | Split a purchase in instalments, shape B (decision 4) |
| `suggest.html` | Instalments found in "CURSO ONLINE 02/04", shape A, in Review |
| `payment.html` | The statement payment, paired, with its score (decisions 6 and 7) |
| `no-card.html` | A card payment with no card account (decision 5) |
| `month.html` | December with the card (decision 3) |
| `month-instalments.html` | Instalments in the month, three ways (decision 1) |

All figures come from the same made-up lines and the approved December of
[the month](../month/README.md), so they add up. `?lang=en` or `?lang=pt`
picks the language, `?t=light` or `?t=dark` the theme. Names and figures are
invented.

Every page is self-contained (CSS and JS inlined). The sources are in
`design-src/cards/`, on top of those of the shell, the month and entry; after
changing any of them, rebuild with:

    python3 design-src/cards/build.py
