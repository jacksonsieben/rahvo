# Categories: the list, categorising, rules and the entry form (issue #46)

## Resumo

Protótipos das categorias do [spec 05](../../spec/05-categories.md): a lista e a
edição das categorias, como categorizar uma transação (à mão, aceitando uma
sugestão, várias de uma vez), as regras, a fila de revisão, a ligação com o
plano do mês, e o que muda no formulário de lançamento de
[lançamentos à mão](../entry/README.md). Celular e desktop, em inglês e
português (Brasil), na direção B do [shell](../shell/README.md) e com os padrões
do [mês](../month/README.md). Só design: nenhum código do app.

Abra [`index.html`](index.html) no navegador. Cada tela segue o que o spec
supõe (a alternativa A). As **13 decisões em aberto** (as 12 do spec e mais uma
do formulário) estão listadas abaixo e no `index.html`; cada uma mostra as
alternativas com `?alt=b` ou `?alt=c` na mesma tela, e
[`compare.html?d=N`](compare.html) as põe lado a lado, para o operador escolher.

## How to open the pages

- `?lang=en` or `?lang=pt` (Brazilian Portuguese). The button at the bottom
  switches too.
- `?t=light` or `?t=dark`; without it the page follows the system.
- `?alt=b` or `?alt=c` on a page that has alternatives shows that alternative
  of its decision; a yellow badge says which. Without it, alternative A, what
  spec 05 assumes.
- `compare.html?d=4&lang=pt` shows the alternatives of decision 4 side by side,
  at phone size. It needs no other file: it carries the screen and builds each
  frame itself, so it works in a viewer that serves only that page.
- On the desktop, the side panel opens only when something is chosen; with
  nothing chosen the column stays empty.
- Every page is interactive: choose, save, undo, follow the links. Nothing is
  kept after a reload.

The pages are generated: edit `design-src/categorias/`, then run
`python3 design-src/categorias/build.py` and commit both. Each page is one file
with its CSS and JS inlined.

| Page | State |
|---|---|
| `transactions.html` | The list with each transaction's category and how it got it (rule, auto, chosen by you, suggested, uncategorised). Start here |
| `transaction.html` | An uncategorised transaction: nothing to suggest, choose a category |
| `suggested.html` | A suggestion below 85%: "Groceries?", yes or another |
| `auto.html` | A suggestion accepted on its own, marked auto, with why and undo |
| `pick.html` | The category picker: search, children under parents, only the transaction's kind |
| `offer.html` | After choosing: "From now on, payments to … are Leisure", with what it changes in the past |
| `bulk.html` | Several transactions selected, one category for all |
| `filter.html` | The list filtered to one category (with its children) |
| `inert.html` | A transfer between your own accounts: no category, and why |
| `saving.html` | A saving: no category (decision 11) |
| `split.html` | Out of scope, and the split annotation (decision 9) |
| `new.html` | The entry form of #26 with a category (the form decision) |
| `categories.html` | Categories: expense and income, parents and children, archived |
| `category.html` | Editing a category: name, parent, mark, what it covers in the plan |
| `category-new.html` | A new category; a name already used is refused |
| `defaults.html` | Restoring the default list |
| `merge.html` | Merging one category into another |
| `archive.html` | Removing a category with history (decision 12) |
| `delete.html` | Deleting a category that was never used |
| `first.html` | The first time: the default set (decision 2) |
| `rules.html` | The rules in order: flows first, then categories; move up and down |
| `rule.html` | Editing a rule, with what saving changes (decision 4) |
| `review.html` | Review: uncategorised payments grouped by payee (decision 10) |
| `group.html` | Categorising a group at once, keeping a rule |
| `plan.html` | A plan item and the categories it covers (decision 7) |
| `plan-conflict.html` | A category already covered by another item (decision 8) |
| `unplanned.html` | The month's unplanned spending, by category |

## Open decisions

The screens show what spec 05 assumes (A). The other alternatives are on the
same page with `?alt=`, and side by side in `compare.html?d=N`.

| # | Decision | The screens assume (A) | Alternatives shown | Page |
|---|---|---|---|---|
| 1 | Hierarchy | One level of children; a parent's total includes them | B flat, with tags; C any depth (Leisure › Travel › Flights) | `categories.html` |
| 2 | The default set | A short default list, created per user, theirs from then on | B start empty; C pick at onboarding, ticked | `first.html` |
| 3 | Kind on the category | Expense or income; the picker shows only the transaction's kind | B no kind: every category for every transaction, so analytics split by sign | `pick.html` |
| 4 | History when a rule changes | Recompute the whole history, with a preview of the closed months and the carry-over | B an optional "applies from"; C closed months are frozen | `rule.html` |
| 5 | Accepting a suggestion on its own | Yes, at 85% or more, marked auto, one tap to undo | B never: every suggestion is asked. Another threshold looks like A with other rows | `transactions.html` |
| 6 | A built-in list of merchants | No: the user's own history and the bank's merchant code | B a small public list per country, in the repository. No screen changes: the reason under "auto" would read "known merchant" | none |
| 7 | A plan item that sets the category | No: linking to an item by hand leaves the category alone | B a default category on the item, marked "from the plan" | `plan.html` |
| 8 | A category covered by two items | Not allowed: the second is refused | B allowed, the first item in plan order wins, with a warning | `plan-conflict.html` |
| 9 | Splitting a transaction | Out of scope: one category, the one most of it was | B a split annotation; the record stays one transaction | `split.html` |
| 10 | Uncategorised in the review queue | The same queue as transfers, grouped by payee | B a Categorise screen of its own; C not asked, only the filter | `review.html` |
| 11 | Categories on transfers and savings | None; savings shown by the account they went to | B an optional category on a saving, for analytics | `saving.html` |
| 12 | Removing a category with history | Archive or merge only; delete only what was never used | B delete allowed: its transactions become uncategorised | `archive.html` |
| form | **The category in the entry form** (not in the spec) | Category first; the plan item that covers it shows under it, with Change | B two fields, category and envelope; C category only, the item follows | `new.html` |

The form decision is a question for the design of #26: until now its form had
one field, the envelope or plan item. With categories, A lets the category pick
the envelope and keeps a way to override it; B keeps both fields and says when
they disagree with the plan; C drops the envelope field, so a payment
with no category counts as unplanned until it gets one.

## What the screens decide

These follow from the spec or from the earlier designs; the operator may still
change them on the PR.

- **How a category got there is always shown**, in the chip after its name:
  *rule*, *auto*, *suggested* ("Groceries?"), or nothing when you chose it.
  The detail says why ("Rule 1: payments to Mercado Aurora").
- **Your own choice wins**: a rule never changes a category you chose, and the
  offer after choosing says how many past transactions it would change.
- **Choosing offers a rule, ticked**, on the payee when there is one, with
  "Change the condition" to edit it. Unticking keeps it to this transaction.
- **Rules have two parts**, flows first (spec 03), then categories, each in its
  own order; the first category rule that matches wins.
- **Marks**: each category has a dot-matrix mark of the shell (shape and colour
  go together); a child takes its parent's. Uncategorised has a dashed chip.
- **Undo** after every change, in the toast, as in the month and the entry form.
- **The month**: the plan item lists the categories it covers, and the
  unplanned screen groups by category and links to the filtered list.

## The figures

Invented data, in `design-src/categorias/assets/data.js`: the December of the
approved month (day 18), the categories of the spec's default table and a few
of the user's own, nine rules, and payees with a past (Lumo Rides, 31
transactions, 27 of them in closed months; Corner Kiosk, none). The sums of the
month come from the entry form's model (spec 04), so a category that moves to
another envelope changes *Free now* the same way on every screen.
