-- Rules and suggestions for categories (docs/spec/05-categories.md).

-- What fits every condition of a rule is of its category, unless the user chose
-- another. The first that fits decides, by `position`.
CREATE TABLE category_rules (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    position integer NOT NULL,
    payee text,
    description text,
    counterparty_iban text,
    account_id uuid,
    side text CHECK (side IN ('out', 'in')),
    -- Amounts whatever the side, without the limits themselves.
    currency text,
    above_minor bigint,
    below_minor bigint,
    -- Days of the month, both included.
    day_from integer CHECK (day_from BETWEEN 1 AND 31),
    day_to integer CHECK (day_to BETWEEN 1 AND 31),
    category_id uuid,
    category_key text,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id),
    CHECK (num_nonnulls(category_id, category_key) = 1),
    -- The side alone would be every expense there is.
    CHECK (num_nonnulls(payee, description, counterparty_iban, account_id, currency, day_from) > 0),
    CHECK ((currency IS NOT NULL) = (num_nonnulls(above_minor, below_minor) > 0)),
    CHECK ((day_from IS NULL) = (day_to IS NULL)),
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, category_id) REFERENCES categories (user_id, id)
);

CREATE INDEX category_rules_user_id ON category_rules (user_id, position);

-- Until now only the user gave categories; anything else is worked out again.
DELETE FROM transaction_categories WHERE source <> 'user';

ALTER TABLE transaction_categories
    -- What a rule set goes with it.
    ADD COLUMN rule_id uuid,
    -- How sure the suggester was, in percent, which one it was, and why.
    ADD COLUMN confidence_pct integer CHECK (confidence_pct BETWEEN 0 AND 100),
    ADD COLUMN suggester_version integer,
    ADD COLUMN reason text CHECK (reason IN ('iban', 'name', 'description', 'merchant_code')),
    -- How many transactions like it have the same category.
    ADD COLUMN alike integer,
    -- It counts without asking. A suggestion that isn't is only a question.
    ADD COLUMN accepted boolean NOT NULL DEFAULT false,
    ADD CHECK ((source = 'rule') = (rule_id IS NOT NULL)),
    ADD CHECK ((source = 'suggestion')
               = (num_nonnulls(confidence_pct, suggester_version, reason, alike) = 4)),
    ADD CHECK (source = 'suggestion' OR NOT accepted),
    ADD FOREIGN KEY (user_id, rule_id) REFERENCES category_rules (user_id, id) ON DELETE CASCADE;

-- Which suggester last worked out each user's categories: they are worked out
-- with the transfers, after them.
ALTER TABLE transfer_passes ADD COLUMN suggester_version integer;
