-- The month screen (issue #6): the record layer as far as it exists without a
-- bank connection, the plan, and what the user decides about periods. The model
-- is docs/spec/01-domain.md, the rules docs/spec/04-month.md.
--
-- No total and no period is stored: both are derived at read time
-- (`rahvo_domain::month`). What points at another table points at
-- `(user_id, id)`, so the database itself refuses a row of one user that refers
-- to a row of another.

-- A place where money sits. The import (M1) adds the connection it comes from.
CREATE TABLE accounts (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('checking', 'savings', 'investment')),
    currency text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    iban text,
    -- Whether it counts in the month.
    tracked boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id),
    UNIQUE (user_id, id, currency)
);

-- One booked movement on one account, as it was reported.
CREATE TABLE transactions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    source text NOT NULL CHECK (source IN ('import', 'manual')),
    -- The provider's id, so importing the same days twice adds nothing.
    provider_tx_id text,
    booked_on date NOT NULL CHECK (booked_on BETWEEN '1970-01-01' AND '2199-12-31'),
    value_on date,
    -- Minor units; negative is money out.
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    description text NOT NULL DEFAULT '',
    counterparty_name text,
    counterparty_iban text,
    raw jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    -- Only a manual transaction can be voided: the user wrote it.
    voided_at timestamptz,
    UNIQUE (user_id, id),
    UNIQUE (account_id, provider_tx_id),
    CHECK ((source = 'import') = (provider_tx_id IS NOT NULL)),
    CHECK (source = 'manual' OR voided_at IS NULL),
    -- The account is the same user's, and so is its currency.
    FOREIGN KEY (user_id, account_id, currency)
        REFERENCES accounts (user_id, id, currency) ON DELETE CASCADE
);

CREATE INDEX transactions_user_id_booked_on ON transactions (user_id, booked_on);

-- The record is insert-only. The one change there is: voiding a manual
-- transaction, once.
CREATE FUNCTION transactions_are_insert_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.source = 'manual'
        AND OLD.voided_at IS NULL
        AND NEW.voided_at IS NOT NULL
        AND to_jsonb(NEW) - 'voided_at' = to_jsonb(OLD) - 'voided_at'
    THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'transactions are insert-only'
        USING ERRCODE = 'integrity_constraint_violation';
END;
$$;

CREATE TRIGGER transactions_are_insert_only
    BEFORE UPDATE ON transactions
    FOR EACH ROW EXECUTE FUNCTION transactions_are_insert_only();

-- What a transaction is, when it is not the default (out: expense, in: income).
CREATE TABLE transaction_flows (
    transaction_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    flow text NOT NULL CHECK (flow IN ('income', 'expense', 'transfer', 'saving', 'ignored')),
    source text NOT NULL CHECK (source IN ('user', 'rule', 'suggestion')),
    FOREIGN KEY (user_id, transaction_id)
        REFERENCES transactions (user_id, id) ON DELETE CASCADE
);

CREATE INDEX transaction_flows_user_id ON transaction_flows (user_id);

-- What the user expects each month. Its name, amount and day are in the
-- versions, so a past month keeps the plan it had.
CREATE TABLE plan_items (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    type text NOT NULL CHECK (type IN ('fixed', 'saving', 'variable', 'expected_income')),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id)
);

CREATE TABLE plan_item_versions (
    plan_item_id uuid NOT NULL,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Holds from the period that starts around this day, until a later version.
    applies_from date NOT NULL CHECK (applies_from BETWEEN '1970-01-01' AND '2199-12-31'),
    name text NOT NULL,
    amount_minor bigint NOT NULL CHECK (amount_minor >= 0),
    due_day integer CHECK (due_day BETWEEN 1 AND 31),
    -- False: the item ends with the period before.
    active boolean NOT NULL DEFAULT true,
    PRIMARY KEY (plan_item_id, applies_from),
    FOREIGN KEY (user_id, plan_item_id) REFERENCES plan_items (user_id, id) ON DELETE CASCADE
);

CREATE INDEX plan_item_versions_user_id ON plan_item_versions (user_id);

-- "Skip it this month", for the period holding `day`.
CREATE TABLE plan_item_skips (
    plan_item_id uuid NOT NULL,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    day date NOT NULL,
    PRIMARY KEY (plan_item_id, day),
    FOREIGN KEY (user_id, plan_item_id) REFERENCES plan_items (user_id, id) ON DELETE CASCADE
);

CREATE INDEX plan_item_skips_user_id ON plan_item_skips (user_id);

-- Which plan item a transaction belongs to.
CREATE TABLE transaction_plan_items (
    transaction_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    plan_item_id uuid NOT NULL,
    source text NOT NULL CHECK (source IN ('user', 'rule', 'suggestion')),
    FOREIGN KEY (user_id, transaction_id)
        REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, plan_item_id) REFERENCES plan_items (user_id, id) ON DELETE CASCADE
);

CREATE INDEX transaction_plan_items_user_id ON transaction_plan_items (user_id);

-- A payer the user confirmed. The main one starts the periods.
CREATE TABLE income_sources (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    is_main boolean NOT NULL DEFAULT false,
    payer_name text,
    payer_iban text,
    currency text NOT NULL,
    expected_minor bigint NOT NULL CHECK (expected_minor > 0),
    tolerance_pct integer NOT NULL DEFAULT 25 CHECK (tolerance_pct BETWEEN 0 AND 100),
    expected_day integer NOT NULL CHECK (expected_day BETWEEN 1 AND 31),
    window_days integer NOT NULL CHECK (window_days BETWEEN 1 AND 15),
    -- The arrival it was confirmed on.
    confirmed_on date NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (payer_name IS NOT NULL OR payer_iban IS NOT NULL)
);

CREATE UNIQUE INDEX income_sources_one_main ON income_sources (user_id) WHERE is_main;
CREATE INDEX income_sources_user_id ON income_sources (user_id);

-- "No, it is not my salary": a payer (`rahvo_domain::month::salary::Payer::key`)
-- that is not suggested again.
CREATE TABLE declined_payers (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    payer_key text NOT NULL,
    PRIMARY KEY (user_id, payer_key)
);

-- A start the user set, which wins over the detected one it replaces.
CREATE TABLE period_starts (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    starts_on date NOT NULL CHECK (starts_on BETWEEN '1970-01-01' AND '2199-12-31'),
    replaces date,
    PRIMARY KEY (user_id, starts_on)
);

-- How much of a closed period's result carries into the next. Without a row, all
-- of it. `day` is one in the middle of the period, so the choice stays with its
-- month when a start moves.
CREATE TABLE period_carries (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    day date NOT NULL,
    carry text NOT NULL CHECK (carry IN ('all', 'nothing', 'part')),
    -- Without a sign: the result has it.
    part_minor bigint CHECK (part_minor >= 0),
    PRIMARY KEY (user_id, day),
    CHECK ((carry = 'part') = (part_minor IS NOT NULL))
);
