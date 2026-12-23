# 05 — Categories

What a category is, how a transaction gets one (by hand, by a rule, by a
suggestion), how categories meet flows, transfers and plan items, and what
happens to the past when a rule changes. Terms come from
[01 — Domain](01-domain.md); transactions arrive as in [02 — Import](02-import.md),
transfers are found as in [03 — Transfers](03-transfers.md), and the month is
[04 — The month](04-month.md). Where this document and 01 disagree, 01 wins
until it is changed.

Why it matters (VISION): the month answers *how much is free*; categories answer
*where did it go*. They are the input to analytics ([06](06-analytics.md)) and
one of the ways a transaction finds its plan item. They are **interpretation**:
every category on a transaction can be changed, undone or recomputed, and the
record never moves (principles 1–3).

Decisions this spec leaves to the operator are listed in
[Open decisions](#open-decisions); the text below follows the option each one
assumes, marked *Assumed* where it matters.

## What a category is

A **category** is a label the user owns, with a stable id.

| Field | Notes |
|---|---|
| `id` | Stable. Renaming, moving or recolouring a category rewrites nothing: assignments point at the id |
| `user_id` | Like every row (principle 8) |
| `name` | User-editable. Unique among the user's categories with the same parent |
| `kind` | `expense` · `income`. Decides which transactions it can label ([Which transactions](#which-transactions-get-a-category)) |
| `parent_id` | Null for a top-level category; otherwise a top-level category of the same `kind`. One level only (spec 01) |
| `icon`, `color` | Display only |
| `archived_at` | Set when archived ([Archiving and merging](#archiving-and-merging)) |
| `default_key` | Set on categories created from the default list (e.g. `groceries`), null on the user's own. Lets the app show the default's name in the user's language until it is renamed |

**Uncategorised** is not a category: it is the absence of an assignment. It
shows as its own bucket wherever totals are grouped by category, and it is what
a suggestion below the threshold leaves behind.

### Hierarchy: one level

*Assumed* (spec 01 already says so): a top-level category may have children,
children have none.

- A transaction may be assigned to a parent or to a child. A parent's total is
  its own transactions plus all its children's; the app shows the parent's own
  part as "Other <parent>".
- Moving a child to another parent, or making it top-level, rewrites nothing:
  totals are derived (principle 3), so every past month regroups at once.
- A parent cannot become a child while it has children.

### Default categories

At sign-up every user gets a small default set, created as their own rows (so
the user may rename, recolour, archive or move any of them; there is no shared
"system" category that crosses users).

*Assumed* list, kept short on purpose (named in the user's language, `en` and
`pt-BR` at first):

| Kind | Top level | Children |
|---|---|---|
| expense | Housing | Rent · Utilities · Home |
| expense | Groceries | |
| expense | Eating out | |
| expense | Transport | Fuel · Public transport · Car |
| expense | Health | |
| expense | Shopping | Clothes · Electronics |
| expense | Leisure | Subscriptions · Travel |
| expense | Bills and fees | Phone and internet · Bank fees · Insurance · Taxes |
| expense | Education | |
| expense | Gifts and donations | |
| income | Salary | |
| income | Other income | Refunds from the state · Interest · Sales |

Transfers and savings have **no** category (they are flows, see below), so the
list has no "Transfer" or "Savings" entry.

New defaults added in a later version are **not** pushed into existing users'
sets; a user can add them from "Add a default category".

## Which transactions get a category

One category per transaction at most (spec 01), and only when its flow is one
that a category can explain:

| Flow | Category | Notes |
|---|---|---|
| `expense` | An `expense` category | A refund (positive amount) takes the category of what it refunds and reduces it |
| `income` | An `income` category | |
| `transfer` | None counted | Moving your own money is not "where it went" |
| `saving` | None counted | Shown in analytics by destination account, as money kept ([04](04-month.md)) |
| `ignored` | None counted | |

The assignment row is **kept, but inert**, when the flow changes to one that
takes no category: if a pair is later undone ([03](03-transfers.md)) and the
transaction is an expense again, its category comes back with it. Nothing the
user said is lost by the matcher changing its mind.

A category of the wrong kind for the current flow (an `expense` category on a
transaction now flowing as `income`) is likewise kept and inert, and the
transaction shows as uncategorised with a hint ("was Groceries while it was an
expense").

### Manual transactions

Editing a manual transaction writes a new row that replaces the old one
(spec 01). Its category is **carried to the new row** with the same source,
like its flow and plan item. Bringing a voided one back brings its category
back too.

### Pending transactions

Pending transactions are never categorised for real (they are replaced on every
sync, spec 01). The app may show the suggestion a pending transaction *would*
get, in grey, but no row is stored.

## Assignment and precedence

The assignment is an interpretation row, like a flow:

| Field | Notes |
|---|---|
| `transaction_id` | One row per transaction at most |
| `category_id` | |
| `source` | `user` · `rule` · `suggestion` (spec 01) |
| `rule_id` | When `source = rule` |
| `confidence` | When `source = suggestion` |
| `suggester_version` | When `source = suggestion`, like `matcher_version` in [03](03-transfers.md) |

Precedence follows spec 01: **user > rule > suggestion**. A rule never
overwrites a `user` category; a suggestion never overwrites either. A
suggestion counts only when its confidence is at or above the auto-accept
threshold (*Assumed* **0.85**, as for transfers); below it, it is shown and the
transaction counts as uncategorised.

## Categorising by hand

- **One transaction.** From the transaction list or its detail: tap the
  category, pick one (only categories of the right kind, archived ones hidden).
  Stored as `source = user`. Choosing "Uncategorised" stores nothing and removes
  the user row, which lets rules and suggestions apply again.
- **Several at once.** Select transactions, pick a category: one `user` row
  each.
- **Ask once, then a rule** (principle 4). After a manual choice, the app
  offers the rule it would create, in plain language, **checked by default**
  (*Assumed*, as in [03](03-transfers.md)):

  > ☑ From now on, payments to **Pingo Doce** are **Groceries**.
  > This also changes **23** past transactions (none chosen by you).

  The condition is built like 03's: counterparty IBAN when there is one,
  otherwise the counterparty name, otherwise a description pattern with digits,
  dates and references stripped. The user can edit it before saving. The
  preview count never includes `user` rows, which the rule will not touch.

Choosing a category by hand never changes other transactions unless the user
keeps the rule.

## Rules

Categories use the rules of spec 01: conditions (account, amount range, sign,
description / counterparty contains or matches, counterparty IBAN, weekday or
day-of-month window) → action **set category**.

- **Order.** Rules run in the user's order. For the category, the first rule
  that matches and sets one wins; later rules may still set other things (a
  flow, a plan item).
- **Kind check.** A rule's category must be of the kind its sign implies
  (negative → `expense`, positive → `income`); a rule with no sign condition
  applies its category only to transactions whose flow matches the category's
  kind.
- **Flow first.** Rules that set a flow and the transfer matcher run first; the
  category is applied after, so a transaction that became a transfer gets no
  counted category ([Which transactions](#which-transactions-get-a-category)).
- **Amount conditions** carry a currency and match only transactions in it
  ([Multi-currency](#multi-currency)).

### When a rule changes: the history

Spec 01 already decides the mechanism: every annotation a rule produced carries
its `rule_id`; editing or deleting the rule removes them and re-runs it. What
that means for the past:

- *Assumed:* **the whole history is recomputed**, as for transfers. A rule says
  what a kind of transaction *is*, not what it was from a date on; the result
  must not depend on when the rule was written. `user` rows are never touched.
- Before saving a new, edited or deleted rule, the app shows **what it would
  change**: how many transactions change category, from what to what, and how
  many of them fall in **closed** periods. It is the same preview mechanism as
  `POST /api/month/preview` ([04](04-month.md)): apply in a database
  transaction, derive, roll back.
- A closed period regroups its analytics. Its cascade changes only if a
  category feeds a plan item ([Plan items](#categories-and-plan-items)); the
  preview then names the periods whose result changes and, where the
  carry-over choice was "all", what that does to the periods after.
- **No "from now on".** *Assumed:* rules carry no start date. When a merchant
  changes what it sells, the user adds a narrower rule (amount, description) or
  fixes the past ones by hand. Open decision 4 offers an optional
  `applies_from` date instead.

### Recompute

Triggers: a sync that inserted transactions, a rule created, edited, reordered
or deleted, a category archived or merged, a flow change (including a transfer
pair made or undone), a new `suggester_version`, a threshold change.

Per user, in one database transaction, after the transfer matcher:

1. Delete every category assignment with source `rule` or `suggestion`.
2. Keep every `user` assignment.
3. Apply rules in order to every transaction without a `user` assignment.
4. Run the suggester over the transactions still without one.
5. Insert the rows; derived plan-item links and the month's projections
   recompute from them.

Full history, not a window, for the same reason as in [03](03-transfers.md):
the result must not depend on sync order. At one person's volume this is cheap;
an incremental pass, if ever needed, must produce the same rows (tests compare
both).

## Suggestions

When no user row and no rule applies, Rahvo may suggest a category. The
suggester runs on the server, with no external service: **no transaction data
leaves the instance** to categorise it (principle 7; no LLM or third-party
categorisation API). *Assumed* signals, summed and capped at 1, versioned with
the suggester:

| Signal | Weight | Notes |
|---|---|---|
| **Same counterparty IBAN**, your past choice | 0.70 | The category the user (or a rule) gave the most recent transactions with this IBAN, if they agree |
| **Same counterparty name**, your past choice | 0.60 | Name normalised (case, accents, legal suffixes such as Lda, S.A., GmbH) |
| **Similar description**, your past choice | 0.40 | Description with digits, dates and references stripped, equal to a past one |
| **Agreement** | +0.20 | The last 3 or more such transactions all have the same category |
| **Disagreement** | −0.30 | Past choices for this counterparty differ |
| **Merchant category code** | 0.50 | When the bank reports an MCC in `raw`, mapped to a default category by a table in code. Only when that default category still exists (not archived, not merged away) |
| **Built-in merchant list** | 0.40 | A small public list of common merchant names per country, mapped to default categories (open decision 6) |

What it means in practice:

- A new supermarket debit whose IBAN the user already labelled Groceries three
  times: 0.70 + 0.20 = **0.90**, auto-accepted, marked "Groceries · auto".
- A first-ever payment at a café that reports MCC 5814: **0.50**, suggested,
  not counted.
- A counterparty the user labelled Groceries once and Shopping once: 0.60 −
  0.30 = **0.30**, below 0.50: nothing is suggested.

Below **0.50** nothing is suggested. Between 0.50 and the threshold the
suggestion is shown and asked ("Groceries?" with Yes · Pick another), and the
answer is a `user` row plus the checked rule offer above.

Past choices by **suggestions** never feed the suggester, only `user` and `rule`
rows, so it cannot reinforce its own guesses.

### Where suggestions are asked

The transfer review queue ([03](03-transfers.md)) gains a second section,
**Uncategorised**, grouped by counterparty: "12 payments to Bolt — what are
they?" One answer categorises the group (as `user` rows) and offers the rule.
The queue badge counts transfers and category questions separately, and
category questions never block anything: an uncategorised expense still counts
in the month as unplanned or against its plan item.

## Categories and plan items

Spec 01 says a plan item `matches` "category, rule or counterparty". This is
how the category part works.

- A plan item may list **categories** it covers (*Assumed:* zero or more; e.g.
  the variable item "Food 200" covers Groceries and Eating out). Covering a
  parent covers its children.
- A category is covered by **at most one** plan item per period, so no
  transaction counts against two items. The plan screen refuses the second
  one and says which item already covers it.
- A transaction with no explicit plan-item link (spec 01's
  `transaction_plan_items`) whose **counted** category is covered by an item
  active in its period is linked to that item. The link is derived, recomputed
  with the categories; it is stored as a plan-item link with `source = rule`
  and a marker that it came from the category, or derived at read time
  (implementation choice; the behaviour is the same).
- Precedence for the plan-item link: a `user` link > a rule that links to a
  plan item > the category's item. Linking a transaction to another item by
  hand overrides its category's item without changing its category.
- Plan items are versioned by period ([01](01-domain.md)); the categories they
  cover are part of the version, so a past month keeps the coverage it had.
- The month's **Unplanned** line ([04](04-month.md)) can be opened grouped by
  category, which is where "what should I plan for?" gets answered.

The reverse, a plan item setting the category of the transactions linked to it,
is open decision 7.

## Archiving and merging

Principle 2: nothing the user said is lost.

- **Archive** (*Assumed* the only way a category with history goes away): the
  category leaves the pickers and new rules, keeps its assignments, and still
  shows in the months that have it, marked archived. Rules that set it keep
  working until edited; the rules screen flags them. Unarchiving brings it back
  as it was.
- **Merge** into another category of the same kind: every assignment, rule
  action and plan-item coverage pointing at it moves to the target, then it is
  archived with a pointer to where it went. The preview says how many
  transactions and rules move. A merge is a user action stored as such, so it
  can be undone while nothing has been assigned to the archived one since.
- **Delete** is allowed only for a category nothing has ever pointed at (no
  assignment, rule, or plan item), which is how creating one by mistake is
  undone. The same rule as for plan items ([01](01-domain.md)).
- Archiving a parent archives its children; merging a parent asks whether its
  children move under the target or become children of the target's parent
  level (top-level).

## Multi-currency

Categories have no currency; a transaction keeps its account's (spec 01).

- **Assignment** is currency-blind: a Groceries payment in BRL and one in EUR
  are both Groceries.
- **Totals** per category are computed per currency. Where one figure is
  needed (analytics, the month), it follows [04](04-month.md)'s open point:
  *Assumed* the main income's currency, others converted at the reference rate
  of [03](03-transfers.md) for the booked date once rates exist; until then
  others are left out, and the figure says how many transactions it left out.
- A **card payment in another currency** on a EUR account is a EUR transaction
  (02); its original currency in `raw` plays no part in its category.
- **Rule amount conditions** name a currency and match only transactions in
  it. A rule with no amount condition matches in every currency.
- The suggester's history signals ignore currency (a Wise BRL payment to the
  same merchant counts).

## Interface

- **Transaction list and detail:** the category as a chip (icon, name, and
  "auto" or "rule" when not chosen by the user). Tap to change. The detail
  says why it has that category ("Rule: Pingo Doce → Groceries", "Suggested:
  same IBAN as 3 earlier payments").
- **Categories screen** (in settings): the tree, by kind, with each category's
  count of transactions and rules; add, rename, recolour, move, archive, merge,
  add a default.
- **Filters:** the transaction list filters by category (a parent includes its
  children) and by Uncategorised.
- Every category total opens the transactions behind it (VISION: every number
  explains itself).

The screens get a design PR in `docs/design/categories/` before any
implementation (the design gate, AGENTS.md).

## API sketch

Bodies typed in `api-types`, errors as `{"error": {"code", "message"}}`.

| Method and path | What |
|---|---|
| `GET /api/categories` | The tree, archived ones included with `archived_at` |
| `POST /api/categories` | Create (name, kind, parent, icon, colour), or from a `default_key` |
| `PATCH /api/categories/{id}` | Rename, recolour, move |
| `POST /api/categories/{id}/archive`, `/unarchive` | |
| `POST /api/categories/{id}/merge` | Body: target id. Returns what moved |
| `DELETE /api/categories/{id}` | Only when nothing ever pointed at it (`category_in_use` otherwise) |
| `PUT /api/transactions/{id}/category` | Body: category id, or null to clear the `user` row. Optional `rule` to create with it |
| `POST /api/transactions/category` | Bulk: ids and category |
| `POST /api/rules/preview` | What a rule change would do (counts, closed periods, month effect); nothing stored |

## Examples

Categories from the default list. Accounts as in [03](03-transfers.md):
**BPI** (EUR), **Wise EUR**, **Wise BRL**, **Wise Jar** (savings).

### 1. A new merchant, then a rule

- 3 Dec, BPI −42.10, counterparty "PINGO DOCE LISBOA", no IBAN. No history,
  no MCC: uncategorised. The queue asks "1 payment to Pingo Doce — what is it?"
- The user picks Groceries. A `user` row is stored, and the offer "From now on,
  payments to Pingo Doce are Groceries" (checked) is kept: a rule.
- 10 Dec, another Pingo Doce debit: the rule sets Groceries (`source = rule`).
- Deleting that rule later removes the 10 Dec category; the 3 Dec one stays,
  because the user chose it.

### 2. A transfer that turns out not to be one

- BPI −500 and a Wise EUR +500 are auto-paired: flow `transfer`, no counted
  category. The user had earlier labelled the BPI debit Rent by hand.
- The user taps **Not a transfer** ([03](03-transfers.md)). The debit is an
  expense again and shows **Rent** again: the user row was kept, inert, all
  along.

### 3. A rule edited after months of use

- A rule says "Bolt → Transport". Bolt starts delivering food; the user edits
  the rule to "Bolt, amount above 15.00 → Eating out" and adds "Bolt → Transport"
  below it.
- The preview: "31 transactions change from Transport to Eating out, 24 of them
  in closed months. Food 200 covers Eating out: October and November go over
  their envelope; the carry-over into December changes by −64.20."
- The user can save (whole history), or tick "only from 1 December" if
  `applies_from` exists (open decision 4), or cancel.

### 4. Across currencies

- Wise BRL −86.00 BRL at a Brazilian supermarket the user labelled Groceries
  before (same IBAN): suggested at 0.90, auto-accepted.
- The December Groceries total in the main income's currency (EUR) shows the
  EUR spending, and "+1 transaction in BRL not included" until reference rates
  exist.

### 5. A saving

- BPI −150 to Wise Jar: flow `saving`, no category. Analytics show it under
  "Kept: Wise Jar", not under any category.

## Open decisions

For the operator to choose. Each has the option this spec assumes in bold; the
spec changes if another is chosen.

1. **Hierarchy.** **One level** (parent and children, as spec 01 says) — or
   flat categories with free tags, or unlimited depth.
2. **Default set.** **A short default list created per user at sign-up** (the
   table above) — or start empty, or let the user pick from a list at onboarding.
3. **Kind on the category.** **Each category is `expense` or `income`**, and the
   picker shows only the right kind — or kind-free categories usable on both.
4. **History when a rule changes.** **Recompute the whole history, with a
   preview that names closed periods and the carry-over effect**; no
   `applies_from` — or offer an optional `applies_from` date on rules ("from now
   on") — or never let a rule change touch closed periods (they freeze at
   close).
5. **Suggestions auto-accepted.** **Yes, at 0.85 like transfers**, marked
   "auto", one tap to undo — or never auto-accept categories (always asked), or
   a different threshold.
6. **Built-in merchant list.** **No built-in list at first**; suggestions come
   from the user's own history and the bank's MCC — or ship a small public list
   per country (PT, BR…), maintained in the repository.
7. **Plan item sets the category.** **No**: linking a transaction to a plan
   item leaves its category alone — or a plan item may name a default category,
   given (as a `rule`-like row) to the transactions linked to it with none.
8. **One category covered by several plan items.** **Not allowed** (at most one
   per period) — or allowed, with the transaction counted against the first
   one in plan order.
9. **Split transactions** (one supermarket receipt, Groceries and Home).
   **Out of scope**: one category per transaction (spec 01) — or a split
   annotation that divides one transaction's amount among categories, without
   touching the record.
10. **Uncategorised in the review queue.** **Yes, grouped by counterparty, in
    the same queue as transfers** — or a separate screen, or not asked at all
    (the user categorises from the list when they want).
11. **Categories on transfers and savings.** **None counted**; savings are shown
    by destination account — or allow a category on a saving (e.g. "Holiday
    fund") for analytics.
12. **Removing a category with history.** **Archive or merge only; delete only
    when nothing ever pointed at it** — or allow delete, turning its
    transactions uncategorised.
