# Roadmap

Milestones in order. Each becomes a set of GitHub issues once its spec is
approved. Order after M3 is tentative.

| # | Milestone | Spec | What it delivers |
|---|---|---|---|
| M0 | Foundation | [ADR 0001](adr/0001-stack.md) | Repo, CI, API and app shells, auth, migrations, Docker compose |
| M1 | Import | [02](spec/02-import.md) | Enable Banking connections (BPI, ActivoBank, Wise), accounts, transactions, consent renewal |
| M2 | Transfers | [03](spec/03-transfers.md) | Transfer matching, review queue, rules |
| M3 | The month | [04](spec/04-month.md) | Plan items, main income and periods, the cascade, carry-over |
| — | **First stable version** | | The core is usable every day |
| M4 | Categories and analytics | [05](spec/05-categories.md), [06](spec/06-analytics.md) | Where the money goes, trends, projection |
| M5 | Credit cards | [07](spec/07-credit-cards.md) (draft) | Card accounts, statements and their payment, instalments |
| M6 | Investments | [08](spec/08-investments.md) | Trading 212: cash movements, deposits as savings, holdings and market value |
| — | Net worth | [09](spec/09-net-worth.md) | How much you have, why it changed, and a projection. In steps: bank accounts with M4, cards with M5, investments with M6 |
| — | Meal card | [10](spec/10-edenred.md) (draft) | Edenred Refeição: setup with the e-mail code and the PIN, automatic sync, wait and backfill as plan B (no manual import) |
| — | Later, no date | | Goals, recurring-item suggestions, shared finances, cash |
