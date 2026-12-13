# Vision

## The problem

Banking apps show balances. Budgeting apps show categories. Neither answers the
question that actually decides what you can do this month:

> 1000 came in. 500 is fixed. About 200 goes on the usual variable things.
> **So 300 is free — and how much of it is left today?**

Nor the follow-up: *this month ran heavy, so how tight should next month be?*

Tools that sync with the bank get the raw data and then misread it. Moving 500
from one of your accounts to another shows up as 500 spent and 500 earned, so
cash flow looks negative while money is in fact left over. Rules written to fix
that rewrite the data, and one bad rule silently breaks the history.

## What Rahvo is

*Rahvo* (from Finnish *raha*, money, and *vuo*, flow: cash flow) is a
self-hosted personal finance app built around **traceability**: for every euro,
where it came from, where it went, when, and what for.

- **Synced, not typed.** Bank accounts connect through PSD2 open banking;
  investment accounts through their own APIs. Entering transactions by hand is
  the exception, not the workflow.
- **The month as a cascade.** Income, minus fixed, minus expected variable,
  equals free to spend — and how much of that is still free today.
- **Months carry over, by default.** A month that overran makes the next one
  start tighter, and says so. Any month can opt out, in full or in part: what
  happened stays in that month and the next one starts clean.
- **Transfers are transfers.** Money moving between your own accounts is one
  movement, never an expense plus an income.
- **Every number explains itself.** Any figure opens the transactions behind it.
- **Web, Android and desktop**, one interface.

## Principles

1. **The bank is the source of truth.** What a provider reports is stored as it
   was reported and never edited.
2. **Interpretation is reversible.** Categories, transfer pairs, the fixed or
   variable label, salary detection: all are annotations on top of the
   imported data. Any of them can be undone or recomputed without losing
   anything.
3. **Derived, never stored.** Balances, totals and the month's cascade are
   computed from transactions and annotations. No total is ever typed.
4. **Suggest, then learn.** When Rahvo is unsure (is this a transfer? is this
   the salary?) it asks once, and the answer becomes a rule.
5. **The month follows the salary.** A month starts the day the main income
   arrives, detected automatically, not on the 1st.
6. **Fast and light.** Small server footprint, an app that opens instantly on a
   mid-range phone.
7. **Self-hosted first, public from day one.** AGPL-3.0. Anyone runs their own
   instance with their own open banking credentials. No personal data, hosts or
   secrets in the repository.
8. **Multi-user-ready.** Every row belongs to a user from the first migration,
   so a hosted instance is the same code as a self-hosted one.

## Who it is for

First, its author: several EU accounts (a traditional bank, a digital bank, a
multi-currency account, a broker), a salary that lands on a slightly different
day each month, and the wish to know what is really free to spend.

Later, anyone in the EU/EEA with accounts reachable through PSD2 who wants the
same answer without handing their data to a third-party service.

## Not in scope (for now)

- Manual-first budgeting and zero-based envelopes in the YNAB style.
- Investment performance analysis beyond what the money moved and what it is
  worth.
- Making payments or moving money. Rahvo reads; it never writes to a bank.

## Later

- **Credit cards** (purchases, instalments, the monthly settlement): planned
  after the first stable version of the core, before investments. See
  [ROADMAP](ROADMAP.md).
- **Shared finances** (a couple or household) and **cash**: possible later, no
  date. The data model does not rule them out.
