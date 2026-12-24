-- Card purchases paid in instalments, and what helps to find the payment of a
-- card's statement (docs/spec/07-credit-cards.md).

-- What the user said of a purchase. Its instalments are never stored: they are
-- worked out from this (`rahvo_domain::instalment`).
CREATE TABLE instalment_plans (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- The whole purchase, or any one of the lines when the bank writes one for
    -- each instalment ("SHOP 03/06").
    transaction_id uuid NOT NULL UNIQUE,
    -- How the user split a purchase booked whole. Null when the bank writes a
    -- line for each: the lines say it.
    count integer CHECK (count BETWEEN 2 AND 99),
    -- What is paid in the end: more than the purchase, with interest inside.
    total_minor bigint CHECK (total_minor > 0),
    -- The month of the first statement that bills one.
    first_month date CHECK (extract(day FROM first_month) = 1),
    -- The month of the statement it ends at, and why.
    ended_month date CHECK (extract(day FROM ended_month) = 1),
    ended_why text CHECK (ended_why IN ('paid_off', 'refunded')),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(count, total_minor, first_month) IN (0, 3)),
    CHECK ((ended_month IS NULL) = (ended_why IS NULL)),
    FOREIGN KEY (user_id, transaction_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE
);

CREATE INDEX instalment_plans_user_id ON instalment_plans (user_id);

-- "Not instalments", of a line that reads like one. It covers the others of the
-- same purchase too.
CREATE TABLE declined_instalments (
    transaction_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (user_id, transaction_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE
);

CREATE INDEX declined_instalments_user_id ON declined_instalments (user_id);

-- What the two signals of a card's payment are worth, in percent: that it left
-- the account that usually pays the card, and that it is a statement's total.
ALTER TABLE accounts
    ADD COLUMN payer_signal_pct integer NOT NULL DEFAULT 20
        CHECK (payer_signal_pct BETWEEN 0 AND 100),
    ADD COLUMN total_signal_pct integer NOT NULL DEFAULT 20
        CHECK (total_signal_pct BETWEEN 0 AND 100);
