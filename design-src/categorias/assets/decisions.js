/*
 * Rahvo mockups, issue #46: the open decisions of spec 05, and one of the
 * design, with the page and the ?alt= that shows each alternative. The index
 * lists them; compare.html?d=<id> shows the alternatives side by side.
 * Alternative A is always what spec 05 assumes. Not app code.
 */
window.rahvoDecisions = [
  { id: "1", title: "Hierarchy", page: "categories.html", alts: [
    ["One level of children", "Parent and children, as spec 05 assumes. Totals of a parent include its children."],
    ["Flat, with tags", "One list without parents; tags group categories in analytics, several per category."],
    ["Any depth", "A child may have children (Leisure › Travel › Flights). Pickers and totals get deeper."]] },
  { id: "2", title: "The default set", page: "first.html", alts: [
    ["A short default list, per user", "Created on the first sign-in; the user's own from then on."],
    ["Start empty", "The user makes every category, or asks for the default list."],
    ["Pick at onboarding", "A step of the first run lists the defaults, ticked, to untick."]] },
  { id: "3", title: "Kind on the category", page: "pick.html", alts: [
    ["Expense or income", "The picker offers only the categories of the transaction's direction."],
    ["No kind", "Every category for every transaction (a refund labelled Groceries). Analytics must then split by sign."]] },
  { id: "4", title: "History when a rule changes", page: "rule.html", alts: [
    ["Recompute the whole history, with a preview", "Saving shows how many change, how many are in closed months, and what the carry-over becomes."],
    ["Optional “applies from”", "The rule asks from when; earlier transactions keep what they had."],
    ["Closed months are frozen", "Only open months change; the preview says what stays."]] },
  { id: "5", title: "Accepting a suggestion on its own", page: "transactions.html", alts: [
    ["Yes, at 85% or more", "Strong suggestions count, marked “auto”; weaker ones are asked (“Groceries?”)."],
    ["Never", "Every suggestion is asked and counts only once you say yes. (Another threshold looks like A with other rows.)"]] },
  { id: "6", title: "A built-in list of merchants", page: null, alts: [
    ["No", "Suggestions learn only from the user's own history and the bank's merchant code."],
    ["A small public list", "Shipped with Rahvo, never sent anywhere. Shows as “auto” with the reason “known merchant”."]],
    note: "No screen changes: the detail of a transaction would only say “known merchant” as the reason. See the README." },
  { id: "7", title: "A plan item that sets the category", page: "plan.html", alts: [
    ["No", "Linking a payment to an item by hand leaves its category as it is."],
    ["A default category on the item", "What you link to the item by hand gets it, marked “from the plan”, unless you chose one."]] },
  { id: "8", title: "A category covered by two items", page: "plan-conflict.html", alts: [
    ["Not allowed", "Adding Groceries to Eating out is refused while Groceries covers it."],
    ["Allowed, the first item wins", "Accepted, with a warning that the payments keep counting in the first item of the plan."]] },
  { id: "9", title: "Splitting a transaction", page: "split.html", alts: [
    ["Out of scope", "One category per transaction: the one most of it was."],
    ["A split annotation", "Parts with a category and an amount each; the record stays one transaction."]] },
  { id: "10", title: "Uncategorised in the review queue", page: "review.html", alts: [
    ["The same queue", "A section of Review, grouped by payee, beside the transfers to confirm."],
    ["A screen of its own", "Review keeps the transfers; a Categorise screen, from Transactions, holds the groups."],
    ["Not asked", "Nothing prompts; the filter “Uncategorised” is there when wanted."]] },
  { id: "11", title: "Categories on transfers and savings", page: "saving.html", alts: [
    ["None", "A transfer or a saving has no category; analytics group savings by the account they went to."],
    ["Allowed on a saving", "An optional category for analytics (Holiday fund); the month still counts it as a saving."]] },
  { id: "12", title: "Removing a category with history", page: "archive.html", alts: [
    ["Archive or merge only", "Delete only what was never used; the rest is archived or merged, with undo."],
    ["Delete allowed", "Deleting makes its transactions uncategorised, and the past months regroup."]] },
  { id: "form", title: "The category in the entry form (design)", page: "new.html", alts: [
    ["Category first; the plan item follows", "The item that covers the category is shown under it, with Change to pick another."],
    ["Two fields side by side", "Category and envelope chosen apart; the form says when they disagree with the plan."],
    ["Category only", "The form has no envelope field; the plan item comes from the category, and is changed after adding."]],
    note: "Not in spec 05: how the form of #26 changes. It decides whether a category is required to count a payment against an envelope." }
];
