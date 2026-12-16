# By hand: transactions and the plan (issue #26)

Mockups for writing, editing and deleting a transaction by hand, and for the
fixed and variable items of the month's plan. They follow
[spec 01](../../spec/01-domain.md), [spec 02](../../spec/02-import.md) and
[spec 04](../../spec/04-month.md), in the approved direction B of the
[shell](../shell/README.md) and the patterns of [the month](../month/README.md).
Design only: no app code.

Open [`index.html`](index.html) in a browser. It links to every state in
English and in Brazilian Portuguese, and lists the decisions and the open
questions.

| Page | State |
|---|---|
| `transactions.html` | The list, with "+": start here to try the whole flow |
| `new.html` | New transaction |
| `errors.html` | New transaction, with fields to fix |
| `failed.html` | New transaction, when the server didn't answer |
| `transaction.html` | A transaction written by hand, with its history |
| `edit.html` | Editing it |
| `delete.html` | Deleting it |
| `imported.html` | A transaction from the bank: no edit or delete |
| `no-account.html` | No account kept by hand yet: no "+" |
| `account.html` | New account by hand (an addition to the issue) |
| `plan.html` | The plan of the month |
| `plan-new.html` | New plan item |
| `plan-errors.html` | New plan item, with fields to fix |
| `plan-edit.html` | Editing an item |
| `plan-delete.html` | Deleting an item, or skipping it this month |
| `plan-empty.html` | No plan yet |

`?lang=en` or `?lang=pt` picks the language, `?t=light` or `?t=dark` the
theme. Under 720 px a form opens in a bottom sheet, from 1100 px in the panel
beside the list. What you change works until the page reloads.

Every page is self-contained (CSS and JS inlined). The sources are in
`design-src/entry/`, on top of those of the shell and the month; after changing
any of them, rebuild with:

    python3 design-src/entry/build.py
