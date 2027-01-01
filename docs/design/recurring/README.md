# Plan items that don't come every month (issue #132)

## Resumo

Mockups e mudanças de spec para itens do plano que não vêm todo mês: por ano
(o domínio), a cada tantos meses, a cada tantas semanas, mais ou menos a cada
6–8 semanas (o barbeiro), e uma vez só: a despesa de um mês ("sei que vou
pagar X no dia Y"), reservada até ser paga, como os fixos. Celular e desktop,
em inglês e português (Brasil). Só design e spec, nada de código do app.

O modelo: um campo a mais em todo item do plano, **Repete**. "Todo mês" continua
o padrão, então o plano de hoje não muda. A despesa única é um item fixo com
"Uma vez só". As ocorrências são calculadas, nunca guardadas.

**Decidido (PR #133):** o operador escolheu a recomendação de cada decisão. O
que vale está nos specs 01, 04 e 06; a implementação é a issue #138, e as
sugestões da decisão 4 são a issue #139.

Cada decisão aparece lado a lado numa caixa tracejada, com a recomendação
marcada:

1. **Como conta no mês.** Recomendo **C**: escolhido por item, com um padrão.
   Para o que vem a cada 3 meses ou menos vezes, reservar uma parte todo mês:
   o seguro de €420 reserva €35 por mês, e janeiro não leva tudo de uma vez.
   Para o que vem mais vezes, e para o gasto único, tudo no mês em que cai.
   As outras opções: A, só no mês em que cai; B, uma parte todo mês para todo
   item. (`count.html`)
2. **Quais intervalos.** Recomendo **A**: meses (12 = todo ano), semanas,
   "mais ou menos a cada N–M semanas" e uma vez. As outras: B, só meses e uma
   vez; C, o Rahvo aprende o intervalo sozinho. (`item-weeks.html`)
3. **A próxima data.** Recomendo **A**:
   - O que é contado em meses segue o calendário: o domínio pago 19 dias
     atrasado continua a vencer em 14 de março.
   - O que é contado em semanas conta a partir do último pagamento.
   - Um pagamento adiantado ou atrasado preenche a ocorrência mais próxima.
   - Uma ocorrência não paga continua esperada (e sinalizada) no mês seguinte,
     até ser paga, pulada ou mudada de data; não conta 0 como os fixos mensais.

   Alternativa: tudo contado a partir do último pagamento, e a data escorrega.
   (`next.html`, `item-once.html`)
4. **Sugestões a partir de transações.** Recomendo **A**: na Revisão, numa issue
   depois dos itens. Os critérios:
   - mesmo recebedor ou descrição;
   - valores a ±25%;
   - intervalos regulares;
   - 3 pagamentos para um ritmo em semanas, 2 com um ano de distância para um
     anual.

   As outras opções: só quando você liga um pagamento à mão, ou nenhuma.
   (`suggest.html`)
5. **"Vem aí".** Recomendo:
   - No mês, um sinal nos últimos 10 dias do período, para o que cai no mês
     seguinte e vale pelo menos €50, e uma linha no detalhe de Fixos. Sem linha
     nova na cascata.
   - Nas Análises, uma lista "Vem aí", e a projeção do ano põe cada pagamento
     no mês em que cai. Isto muda a decisão 13 do spec 06.

   (`month.html`, `analytics.html`)

Open [`index.html`](index.html) in a browser. It links to every state in
English and in Brazilian Portuguese.

## Open decisions

| # | Decision | Options shown | Recommended | Page |
|---|---|---|---|---|
| 1 | How it counts in the month | (A) all in the month it falls in · (B) a part every month, for every item · (C) chosen per item; by default a part every month when it comes every 3 months or less often | C | `count.html`, `item-year.html` |
| 2 | Which rhythms | (A) months, weeks, about every few weeks, once · (B) months and once only · (C) A, and Rahvo learns the range | A | `item-weeks.html` |
| 3 | The next date | (A) months on the calendar, weeks from the last payment · (B) always from the last payment; and not paid on its date: stays expected · counts 0 | A; stays expected | `next.html`, `item-once.html` |
| 4 | Suggestions from recurring transactions | (A) in Review, built after the items · (B) only when you link a payment by hand · (C) none | A | `suggest.html` |
| 5 | Coming up | month: a signal and a line in Fixed's detail · a line under the cascade · nowhere; Analytics: in the month it falls in · a share every month | the first of each | `month.html`, `analytics.html` |

The one-off expense the operator added on the issue is not a decision of its
own: it is `repeat: once`, drawn in `item-once.html`, on the plan and in the
month (the dentist).

## What is decided here

- One more field on every plan item, **Repeats**: every month (the default),
  every year, every few months, every few weeks, about every few weeks, just
  once. A date goes with it: the next occurrence (for about every few weeks,
  the last payment; for once, its only date).
- A one-off expense is a plan item that repeats once. "Add a one-off expense"
  opens the same form with "Just once" chosen. Once paid it leaves the plan
  screen and stays in the month it had.
- Occurrences are worked out from the rhythm, the date and the payments linked
  to the item, never stored, like every other total.
- The plan stays by type. These items sit in Fixed, Saving or Variable with the
  others, below "Not every month", each saying its rhythm and next date.
  "Next twelve months" shows when each falls.
- The month gets no new line. What falls in the period and the parts put aside
  count on their type's line; its detail lists them apart.
- A part put aside is drawn as twelve cells: ■ put aside, ○ still to put aside.
  Elsewhere: ■ on a date or paid, ○ to come, ◗ around then or a part put aside,
  ◆ late.
- Forms follow `entry/`. Here they sit on the page beside the decision they
  depend on; in the app they open in the sheet, panel or modal of `entry/`.

## Specs changed

- [01, Plan item](../../spec/01-domain.md#plan-item): the fields `repeat`, `on`
  and `spread`, and how occurrences are worked out.
- [04, the month](../../spec/04-month.md#items-that-dont-come-every-month): how
  an occurrence and a part put aside count in the cascade, and the signals
  (late, coming up).
- [06, Projection](../../spec/06-analytics.md#projection): occurrences projected
  in the period they fall in; decision 13.

These sections describe the recommended option of each decision, and say so.
They change with the answers.

## Pages

| Page | State |
|---|---|
| `plan.html` | The plan in December, with the four items under "Not every month" and the next twelve months |
| `item-year.html` | New item every year: the domain (decision 1, short) |
| `item-weeks.html` | New item about every 6–8 weeks: the barber, with the payments it learns from (decision 2) |
| `item-once.html` | New one-off expense: the dentist on 21 Dec (decision 3, not paid on its date) |
| `count.html` | How it counts in the month: the car insurance three ways, and the rules of a part put aside (decision 1) |
| `next.html` | The next date: early, late, not at all, for each rhythm, with the late signals (decision 3) |
| `suggest.html` | Review: the barber and the domain found in what was paid (decision 4) |
| `month.html` | December with the four items, and "coming up in January" (decision 5) |
| `analytics.html` | Coming up, and where the year projection puts them (decision 5) |

All figures come from the approved December of [the month](../month/README.md)
(27 Nov – 26 Dec, today 18 Dec), with four items added:

| Item | Amount | Repeats | December |
|---|---|---|---|
| Car insurance | €420 | every year, 12 Jan, a part every month | part of €35, €385 of €420 put aside |
| Website domain | €15 | every year, 14 Mar, a part every month | part of €1.25 |
| Barber | €22 | about every 6–8 weeks | paid 16 Dec; next 27 Jan – 10 Feb |
| Dentist | €90 | once, 21 Dec | to come |

These items move December's figures: Fixed becomes €1,380.65, Unplanned €27.40
(the barber's payment moved from Unplanned to Fixed), and Free now €55.45.
`?lang=en` or `?lang=pt` picks the language, `?t=light` or `?t=dark` the theme.
Names and figures are invented.

Every page is self-contained (CSS and JS inlined). The sources are in
`design-src/recurring/`, on top of those of the shell, the month, entry and
cards. After changing any of them, rebuild with:

    python3 design-src/recurring/build.py
