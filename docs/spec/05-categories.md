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

Decisions already taken are listed in [Decided](#decided); those still open
are in [Open decisions](#open-decisions), and the text below follows the option
each one assumes, marked *Assumed* where it matters.

## What a category is

A **category** is a label with a stable id. There are two sorts
([Built-in and own categories](#built-in-and-own-categories)):

- **Built-in** categories, defined by Rahvo, the same for every user, which the
  user cannot rename, move or remove;
- the user's **own** categories, which they create and manage.

Both behave the same way on a transaction. An own category has:

| Field | Notes |
|---|---|
| `id` | Stable. Renaming, moving or recolouring a category rewrites nothing: assignments point at the id |
| `user_id` | Like every row (principle 8) |
| `name` | User-editable. Unique among the user's categories with the same parent, and different from the built-in names in the user's language |
| `kind` | `expense` · `income`, always one of the two (decided). Decides which transactions it can label ([Which transactions](#which-transactions-get-a-category)) |
| `parent_id` | Null for a top-level category; otherwise a top-level category, built-in or own, of the same `kind`. One level only (spec 01) |
| `icon`, `color` | Display only |
| `archived_at` | Set when archived ([Archiving and merging](#archiving-and-merging)) |

A built-in category has a stable `key` (e.g. `groceries`) instead of a uuid, a
`kind`, an optional parent key, an icon, and a name per language. It lives in
code (`rahvo-domain`), not in a table, so it needs no `user_id` and is the same
on every instance.

**Uncategorised** is not a category: it is the absence of an assignment. It
shows as its own bucket wherever totals are grouped by category, and it is what
a suggestion below the threshold leaves behind.

### Hierarchy: one level

Decided (and spec 01 already says so): a top-level category may have children,
children have none.

- A transaction may be assigned to a parent or to a child. A parent's total is
  its own transactions plus all its children's; the app shows the parent's own
  part as "Other <parent>".
- Moving a child to another parent, or making it top-level, rewrites nothing:
  totals are derived (principle 3), so every past month regroups at once.
- A parent cannot become a child while it has children.

### Built-in and own categories

Decided: Rahvo ships a **fixed set of built-in categories**, and each user may
add their own beside them. A fixed set means the category Rahvo suggests, or
puts on automatically, is one the user knows and that means the same thing for
everyone, so saying "yes, that is right" is easy; it also lets the bank's
merchant codes map to a category that always exists.

The built-in list (named in the user's language, `en` and `pt-BR` at first; the
exact list is fixed in the implementation PR):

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

Transfers and savings have **no** category (they are flows, see below; decided),
so the list has no "Transfer" or "Savings" entry.

What the user can and cannot do with them (*Assumed*, see open decisions A–C):

- **Cannot** rename, move, merge away or delete a built-in category. Its name
  follows the app's language.
- **Can hide** one they never use: it leaves the pickers and the categories
  screen's main list, and still shows wherever it was used. Unhiding brings it
  back.
- **Can add own children** under a built-in parent (e.g. "Pets" under a
  built-in top level, or "Gym" under Health), and own top-level categories.
- **Can merge an own category into a built-in one**, not the other way round.

The built-in list only grows: a later version may **add** a built-in category
(it appears for every user), never removes or re-keys one. One that turns out
wrong is **retired**: hidden for everyone, still shown where used, no longer
suggested.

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
| `category` | An own category's id or a built-in category's key (exactly one) |
| `source` | `user` · `rule` · `suggestion` (spec 01) |
| `rule_id` | When `source = rule` |
| `confidence` | When `source = suggestion` |
| `suggester_version` | When `source = suggestion`, like `matcher_version` in [03](03-transfers.md) |

Precedence follows spec 01: **user > rule > suggestion**. A rule never
overwrites a `user` category; a suggestion never overwrites either. A
suggestion counts only when it is **auto-accepted** ([Auto-accept](#auto-accept));
otherwise it is shown and the transaction counts as uncategorised.

## Categorising by hand

- **One transaction.** From the transaction list or its detail: tap the
  category, pick one (only categories of the right kind; archived and hidden ones left out).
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

- Decided: **the whole history is recomputed**, as for transfers. A rule says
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
- **No "from now on"** (decided). Rules carry no start date. When a merchant
  changes what it sells, the user adds a narrower rule (amount, description) or
  fixes the past ones by hand.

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
| **Same counterparty IBAN**, your past choice | 0.70 | The category the user (or one of their rules) gave the most recent transactions with this IBAN, if they agree |
| **Same counterparty name**, your past choice | 0.60 | Name normalised (case, accents, legal suffixes such as Lda, S.A., GmbH) |
| **Similar description**, your past choice | 0.40 | Description with digits, dates and references stripped, equal to a past one |
| **Agreement** | +0.20 | The last 3 or more such transactions all have the same category |
| **Disagreement** | −0.30 | Past choices for this counterparty differ |
| **Merchant category code** | 0.50 | When the bank reports an MCC in `raw`, mapped to a built-in category by a table in code (never to an own category). Not when that built-in category is retired |
| **Built-in merchant list** | 0.40 | A small public list of common merchant names per country, mapped to built-in categories (open decision 6) |

What it means in practice:

- A new supermarket debit whose IBAN the user already labelled Groceries by
  hand three times: 0.70 + 0.20 = **0.90**, and the user confirmed the same
  IBAN before: auto-accepted, marked "Groceries · auto".
- A first-ever payment at a café that reports MCC 5814: **0.50**, suggested,
  not counted. Even with a higher score it would not be auto-accepted: the user
  never confirmed anything similar.
- A counterparty the user labelled Groceries once and Shopping once: 0.60 −
  0.30 = **0.30**, below 0.50: nothing is suggested.

Below **0.50** nothing is suggested. Between 0.50 and the threshold the
suggestion is shown and asked ("Groceries?" with Yes · Pick another), and the
answer is a `user` row plus the checked rule offer above.

Past choices by **suggestions** never feed the suggester, only `user` and `rule`
rows, so it cannot reinforce its own guesses.

### Auto-accept

Decided: a suggestion is **auto-accepted only when both** hold:

1. its confidence is at or above **0.85**; and
2. the user has **confirmed this category on a similar transaction** before: a
   `user` assignment of the same category on a transaction with the same
   counterparty IBAN, or failing that the same normalised counterparty name, or
   failing that the same stripped description. Answering "Yes" to a suggestion
   counts; a rule's row or another suggestion does not (open decision D).

So the merchant code or a merchant list alone never puts a category on
automatically; they only make a question. An auto-accepted category is marked
"auto" on the transaction and the user can **always** change it with one tap:
the change is a `user` row, which nothing overwrites afterwards.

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
  cover are part of the version, so a past month keeps the coverage it had. An
  item extended to months from before the plan covers its categories there too.
- The month's **Unplanned** line ([04](04-month.md)) can be opened grouped by
  category, which is where "what should I plan for?" gets answered.

The reverse, a plan item setting the category of the transactions linked to it,
is not done (decided): linking a transaction to a plan item leaves its category
alone.

## Archiving and merging

Principle 2: nothing the user said is lost.

These apply to **own** categories. A built-in category is never archived,
merged away or deleted; the user can only hide it
([Built-in and own categories](#built-in-and-own-categories)).

- **Archive** (decided: with merge, the only way a category with history goes away): the
  category leaves the pickers and new rules, keeps its assignments, and still
  shows in the months that have it, marked archived. Rules that set it keep
  working until edited; the rules screen flags them. Unarchiving brings it back
  as it was.
- **Merge** into another category of the same kind, own or built-in: every assignment, rule
  action and plan-item coverage pointing at it moves to the target, then it is
  archived with a pointer to where it went. The preview says how many
  transactions and rules move. A merge is a user action stored as such, so it
  can be undone while nothing has been assigned to the archived one since.
- **Delete** is allowed only for a category nothing has ever pointed at (no
  assignment, rule, or plan item), which is how creating one by mistake is
  undone. The same rule as for plan items ([01](01-domain.md)).
- Archiving an own parent archives its own children; merging a parent asks whether its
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
- **Categories screen** (in settings): the tree, by kind, built-in and own
  together (own ones marked), with each category's count of transactions and
  rules. Own categories: add, rename, recolour, move, archive, merge. Built-in
  ones: hide, unhide, add an own child.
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
| `GET /api/categories` | The tree: built-in ones (by key, named in the user's language, with `hidden`) and own ones (archived included, with `archived_at`) |
| `POST /api/categories` | Create an own category (name, kind, parent id or built-in key, icon, colour) |
| `PATCH /api/categories/{id}` | Own only: rename, recolour, move (`category_built_in` for a built-in key) |
| `POST /api/categories/{id}/archive`, `/unarchive` | Own only |
| `POST /api/categories/{key}/hide`, `/unhide` | Built-in only |
| `POST /api/categories/{id}/merge` | Own only. Body: target id or built-in key. Returns what moved |
| `DELETE /api/categories/{id}` | Own only, and only when nothing ever pointed at it (`category_in_use` otherwise) |
| `PUT /api/transactions/{id}/category` | Body: own category id or built-in key, or null to clear the `user` row. Optional `rule` to create with it |
| `POST /api/transactions/category` | Bulk: ids and category |
| `POST /api/transactions/category/undo` | Takes back a choice: the body is what the choice answered |
| `GET /api/transactions/{id}/category-rules` | The rules that could be offered with a choice, the surest first |
| `GET /api/review/categories` | What has no category, grouped by payee |
| `GET /api/category-rules`, `POST`, `PUT` and `DELETE /api/category-rules/{id}` | The rules, in their order |
| `PUT /api/category-rules/order` | Every rule's id, in the new order |
| `POST /api/category-rules/preview` | What a rule change would do (counts, closed periods, month effect); nothing stored |

## Examples

Categories from the built-in list. Accounts as in [03](03-transfers.md):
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
- The user can save (the whole history changes) or cancel. There is no "only
  from 1 December"; to keep October and November as Transport, the user fixes
  those by hand.

### 4. Across currencies

- Wise BRL −86.00 BRL at a Brazilian supermarket the user labelled Groceries
  by hand before (same IBAN): suggested at 0.90 with a confirmed similar
  transaction, auto-accepted.
- The December Groceries total in the main income's currency (EUR) shows the
  EUR spending, and "+1 transaction in BRL not included" until reference rates
  exist.

### 5. A saving

- BPI −150 to Wise Jar: flow `saving`, no category. Analytics show it under
  "Kept: Wise Jar", not under any category.

## As built

What the code settles where the text above leaves room: the categories
(`crates/domain/src/category.rs`, `crates/api/src/categories.rs`,
`migrations/0014_categories.sql`), then the rules and suggestions
(`crates/domain/src/categorise/`, `crates/api/src/categorise.rs` and
`category_rules.rs`, `migrations/0017_category_rules.sql`).

- **A category is one string in the API**: a built-in one's key (`groceries`) or
  an own one's id. Built-in names come in the language asked for
  (`GET /api/categories?language=pt-BR`), English when it has none.
- **Names.** Two own categories can't have the same name in the same place
  (whatever the case, archived ones included), and none can have the name of a
  built-in one: `category_name_taken`.
- **A merge is a pointer that is followed when reading.** No assignment and no
  plan item is rewritten, so undoing it is taking the pointer away
  (`POST /api/categories/{id}/unarchive`). Its children go to the top level
  unless asked otherwise (`children: "under_target"`). When plan items covered
  both, the target's item stands.
- **Archiving a parent** archives its own children with it, and unarchiving it
  brings back those, not the ones archived before. Unarchiving a child brings
  its parent back too.
- **Hiding a built-in parent** hides its built-in children; own children stay in
  the pickers. Unhiding a child unhides its parent.
- **A category that doesn't count is kept.** When a transaction becomes a
  transfer, a saving or ignored, or changes sides, its category stays on it as
  `idle_category` and counts again if that is undone. Giving one of the wrong
  kind is refused (`category_wrong_kind`).
- **The plan item that comes from the category is derived when reading**, never
  stored: `plan_item_id` is what the user linked, `category_item_id` what the
  category says, and `outside_plan` that the user said "in none of them".
- **What an item covers** is part of its version. Fixed and variable items cover
  expense categories, expected income covers income ones, savings none. A second
  item for the same category, or for a parent or child of it, at the same time is
  refused (`category_covered`).
- **Filter:** `GET /api/transactions?category=<category>`, children included, or
  `category=none` for the expenses and incomes without one.
- **Totals** (`Month.categories`) are in the main income's currency, as the rest
  of the month.
- **Rules about categories are apart from the ones about transfers**
  ([03](03-transfers.md)): their own table and routes. The transfer ones run
  first, and the rules screen shows them on top.
- **Conditions:** payee, words in the description, account number, account, side,
  amount and days of the month (the last day may be before the first: 28 to 5).
  The weekday is not one yet: the approved mockup has no field for it. Amounts are strict:
  "above 15.00" leaves 15.00 out. The side alone is not a rule (`rule_empty`).
  On a credit card the day is the one of the purchase, as in the month, and
  money in is a refund: it takes an expense category ([07](07-credit-cards.md)).
- **Where a kept rule goes.** When another of the same kind has the same
  conditions, that one sets the new category instead. Otherwise it goes above the
  first rule that would give the chosen transactions another category, or it
  would do nothing for the next ones like them; with none, it goes last.
- **A rule with no effect says why.** The list has how many transactions each
  one set, how many of those are in closed months, and `overtaken`: how many it
  fits but a rule above decides. Zero set and some overtaken means "move it up".
- **Narrowing a rule** offers to keep the old one just below, for what the new
  one no longer fits (`keep_rest`, checked by default): example 3 in one step.
- **"Yes" and "Right" save with one tap**, as a choice of the person, without
  offering a rule: the approved mockup shows none there. "Pick another" does.
- **Several at once** offers no rule. All of them must take the same kind of
  category. The approved mockup has it from 720 px; on a phone, the groups of
  Review do it.
- **Undo** sends back what the choice answered: what each transaction had been
  given before, and the rule that was kept or changed.
- **A question about categories is a group of one payee.** They are under the
  questions about transfers; the badge in the navigation counts only the
  latter, and the section has a count of its own. What moves inside an
  investment account, or on one that isn't tracked, is not asked about: the
  month doesn't see it ([08](08-investments.md)).
- **Unplanned by category** is of the open month, by top-level category.

## Decided

Answered by the operator on the spec's PR.

| # | Question | Decision |
|---|---|---|
| 1 | Hierarchy | **One level**: parent and children |
| 2 | Default set | **Fixed built-in categories made by Rahvo, plus the user's own** ([Built-in and own categories](#built-in-and-own-categories)) |
| 3 | Kind on the category | **Always `expense` or `income`**; no kind-free categories |
| 4 | History when a rule changes | **Recompute the whole history**, with a preview naming closed periods and the carry-over effect; no `applies_from` |
| 5 | Auto-accept | **At 0.85 and only when the user confirmed the category on a similar transaction**; always changeable by the user ([Auto-accept](#auto-accept)) |
| 7 | Plan item sets the category | **No** |
| 8 | One category in several plan items | **No**, at most one per period |
| 9 | Split transactions | **Not for now**: one category per transaction. To revisit later |
| 10 | Uncategorised in the review queue | **Yes**, grouped by counterparty, in the same queue as transfers |
| 11 | Categories on transfers and savings | **None** |
| 12 | Removing a category with history | **Archive or merge only**; delete only when nothing ever pointed at it |

## Open decisions

For the operator to choose. Each has the option this spec assumes in bold; the
spec changes if another is chosen.

6. **Built-in merchant list.** **No list at first**; a first payment at a
   merchant gets a suggestion only from the bank's merchant category code (MCC),
   when the bank sends one — or ship a small public list in the repository that
   maps common merchant names per country (e.g. supermarkets, fuel stations,
   ride apps in PT and BR) to built-in categories, so a first payment at a known
   merchant is suggested even without an MCC. Either way it only makes a
   question, never an automatic category (decision 5).

New, from the answers above:

- **A. Hiding built-in categories.** **The user can hide a built-in category**
  they never use (out of the pickers, still shown where used) — or every
  built-in category is always shown.
- **B. Own categories under built-in ones.** **Allowed**: an own child under a
  built-in parent (e.g. "Gym" under Health) — or own categories only at the top
  level or under own parents.
- **C. The built-in list.** **The table in
  [Built-in and own categories](#built-in-and-own-categories)**, fixed in the
  implementation PR — or another list. Since the user cannot rename built-in
  ones, their names matter more now.
- **D. What counts as "confirmed on a similar transaction".** **A `user`
  assignment (a manual choice or a "Yes" to a suggestion) on a transaction with
  the same counterparty IBAN, else the same normalised counterparty name, else
  the same stripped description**; rows made by rules do not count — or rules
  the user created count as confirmation too.
