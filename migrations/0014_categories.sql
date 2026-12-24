-- Categories (docs/spec/05-categories.md): where the money went. Rahvo's own
-- categories live in code (`rahvo_domain::category`) and are named here by their
-- key; these tables hold what each user adds and says.

CREATE TABLE categories (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('expense', 'income')),
    -- The one it is inside of: the user's, or a built-in one.
    parent_id uuid,
    parent_key text,
    -- The shape it is drawn with, unless it has a parent.
    mark text NOT NULL,
    archived_at timestamptz,
    -- Merged into another: what points at this one counts as that one. Nothing
    -- is rewritten, so undoing the merge is emptying these.
    merged_into_id uuid,
    merged_into_key text,
    -- Whether its children went under that one, or to the top level.
    merged_children_under boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id),
    CHECK (num_nonnulls(parent_id, parent_key) <= 1),
    CHECK (num_nonnulls(merged_into_id, merged_into_key) <= 1),
    CHECK (num_nonnulls(merged_into_id, merged_into_key) = 0 OR archived_at IS NOT NULL),
    CHECK (parent_id <> id),
    CHECK (merged_into_id <> id),
    FOREIGN KEY (user_id, parent_id) REFERENCES categories (user_id, id),
    FOREIGN KEY (user_id, merged_into_id) REFERENCES categories (user_id, id)
);

-- The built-in categories a user never uses.
CREATE TABLE hidden_categories (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    category_key text NOT NULL,
    PRIMARY KEY (user_id, category_key)
);

-- Which category a transaction was given. The row stays when the transaction
-- turns into something that takes no category, and then doesn't count.
CREATE TABLE transaction_categories (
    transaction_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    category_id uuid,
    category_key text,
    source text NOT NULL CHECK (source IN ('user', 'rule', 'suggestion')),
    CHECK (num_nonnulls(category_id, category_key) = 1),
    FOREIGN KEY (user_id, transaction_id)
        REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    -- A category in use can't be deleted.
    FOREIGN KEY (user_id, category_id) REFERENCES categories (user_id, id)
);

CREATE INDEX transaction_categories_user_id ON transaction_categories (user_id, category_id);

-- The categories a plan item covers, version by version, so a past month keeps
-- the coverage it had.
CREATE TABLE plan_item_categories (
    plan_item_id uuid NOT NULL,
    applies_from date NOT NULL,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    category_id uuid,
    category_key text,
    CHECK (num_nonnulls(category_id, category_key) = 1),
    FOREIGN KEY (plan_item_id, applies_from)
        REFERENCES plan_item_versions (plan_item_id, applies_from) ON DELETE CASCADE,
    FOREIGN KEY (user_id, plan_item_id) REFERENCES plan_items (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, category_id) REFERENCES categories (user_id, id)
);

CREATE UNIQUE INDEX plan_item_categories_once
    ON plan_item_categories (plan_item_id, applies_from, COALESCE(category_id::text, category_key));
CREATE INDEX plan_item_categories_user_id ON plan_item_categories (user_id, category_id);

-- A row without a plan item says "in none", though an item covers its category.
ALTER TABLE transaction_plan_items ALTER COLUMN plan_item_id DROP NOT NULL;
