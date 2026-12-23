# Analytics: where the money goes, trends and the projection (issue #47)

## Resumo

Protótipos das análises do [spec 06](../../spec/06-analytics.md): para onde foi o
dinheiro no período, se isso está mudando entre períodos, e onde o período e o
ano vão terminar. Celular e desktop, em inglês e português (Brasil), na direção B
do [shell](../shell/README.md) e com os padrões do [mês](../month/README.md) e de
[lançamentos à mão](../entry/README.md). Só design: nenhum código do app.

Abra [`index.html`](index.html) no navegador. Cada tela segue o que o spec supõe.
As **16 decisões** (as 14 do spec, uma levantada aqui e uma pedida na revisão do PR: como desenhar o gasto por período; a 11 e a 16 já foram decididas no PR, as outras 14 estão em aberto) estão em
[`options.html`](options.html), cada uma com as alternativas lado a lado e os
mesmos números das outras telas, para o operador escolher.

## Open decisions

The screens show what spec 06 assumes. `options.html#dN` shows decision *N* with
its alternatives side by side.

| # | Decision | The screens assume | Alternatives shown |
|---|---|---|---|
| 1 | Where analytics lives | A section under the month's cascade, and a full screen it opens. On the desktop it also has a line under Month in the sidebar | A sixth place in the navigation; a tab inside Month |
| 2 | Which year | The 12 periods named January to December | The calendar year |
| 3 | How the rest of the period is projected | Plan still to come + the usual unplanned spending for the days left; pace (labelled Rough) with fewer than 3 closed periods; nothing before day 5 | Always the current pace; plan only |
| 4 | One figure or a range | One figure, labelled “estimate” | The 25th–75th percentile range |
| 5 | Periods of different lengths | Totals per period, the open one compared at the same day | Normalised to 30 days |
| 6 | The usual, and what is above it | Median of the last 6 closed periods (3 needed); above when > 1.5 × and ≥ €50, the month's thresholds | Looser thresholds (1.25 × and €20); a setting |
| 7 | Other currencies | Left out of the totals, with a line that lists them | One view per currency |
| 8 | Plan against actual | Not in analytics: the month compares with the plan, analytics with the past | The envelope beside its category, when one item is one category |
| 9 | Other ways to cut it | The top 5 counterparties inside a category, and a filter by account | A counterparty view of its own; no counterparties |
| 10 | Income | Split by source: main income and the rest | Income categories (needs spec 05) |
| 11 | Balances over time | **Decided on the PR:** not in analytics. Balances over time belong to net worth, [spec 09](../../spec/09-net-worth.md) | A balance line per account (not chosen) |
| 12 | The partial first period | Shown, marked partial, left out of every usual | Hidden |
| 13 | Yearly and irregular bills | Not projected, and said under the year | Yearly plan items; a “usual per year” |
| 14 | How many categories under the month | The 3 largest and the rest | 5; the proportion bar only |
| 15 | **Saving still to come: Spent or Kept?** (not in the spec) | In Kept | In Spent, as the spec's formula reads |
| 16 | Spent per period: how to draw it (asked on the PR) | **Decided on the PR:** bars, on every screen with the chart; the open period solid so far and pale up to its projection, the usual dashed | Cells of ▲ and ○, and the distance from the usual, were dropped |

Decision 15 is a question about the spec itself. Its projection says *spent so
far + plan still to come + the usual unplanned*, and the plan still to come
includes the saving item. Read word for word, December's €300 saving would show
up as spending at close. The mockups count it in Kept, as analytics does
everywhere else. If the operator agrees, spec 06 needs one line changed.

## The figures

Worked out with the rules of spec 06 in `design-src/analytics/assets/model.js`,
from the December of the approved month (day 22, Free now €112.70) and eleven
invented periods before it. History starts on 9 January, in the middle of a
period, so January is partial. One transaction in BRL shows how other
currencies are left out. Every name and amount is invented.

## Pages

| Page | State |
|---|---|
| `month.html` | The month with Where it went under the cascade (`?where=3`, `5` or `bar` for decision 14) |
| `analytics.html` | December so far: the four lines, every category, the trend, the projection. Start here |
| `category.html` | A category above its usual: sub-categories, top 5 counterparties, last periods, transactions |
| `no-category.html` | No category, and the way to categorise it |
| `picker.html` | The sheet for periods and accounts |
| `closed.html` | A closed period, November; `?p=0` is the partial January |
| `range.html` | The last 6 periods added up; `?n=3` the last 3 |
| `year.html` | The year: so far and projected |
| `young.html` | Only 2 closed periods: no usual yet, a rough projection |
| `early.html` | Day 3: too early to project |
| `late.html` | The salary is late: the period has no end date |
| `options.html` | The open decisions, side by side |

Every page takes `?lang=en` or `?lang=pt`; the pill switches the theme, the
design notes and the language. A wide window shows the desktop layout: a
sidebar, categories beside the trend, the table of categories by period, and
details in a panel instead of a bottom sheet. The panel lies over the other column, beside what was clicked, and moves nothing on the page.

## Sources

The pages are generated: edit `design-src/analytics/` and rebuild from the
repository root.

```sh
python3 design-src/analytics/build.py
```

`build.py` inlines the shell, month and entry styles and scripts, so each page
opens on its own from the file system.
