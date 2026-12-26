-- Instalments of a fixed payment, with interest and the tax on it inside, and
-- what the user corrects of each one (docs/spec/07-credit-cards.md, "Interest on
-- instalments").

ALTER TABLE instalment_plans
    -- What the bank charges, in thousandths of a percent: 9.9% is 9900. The
    -- interest of a year, and the tax on that interest. Null: equal parts. With
    -- them, `total_minor` is what the purchase cost.
    ADD COLUMN rate_millipct integer CHECK (rate_millipct BETWEEN 1 AND 1000000),
    ADD COLUMN tax_millipct integer CHECK (tax_millipct BETWEEN 0 AND 100000),
    ADD CHECK ((rate_millipct IS NULL) = (tax_millipct IS NULL)),
    ADD CHECK (rate_millipct IS NULL OR count IS NOT NULL),
    ADD UNIQUE (user_id, id);

-- What the user said of one instalment of a split purchase. What is null is
-- worked out (`rahvo_domain::instalment`).
CREATE TABLE instalment_corrections (
    plan_id uuid NOT NULL,
    -- Which instalment, from 1.
    number integer NOT NULL CHECK (number BETWEEN 1 AND 99),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- The part of the purchase it pays.
    capital_minor bigint CHECK (capital_minor >= 0),
    -- The bank's lines of its interest, and of the tax on that interest.
    interest_id uuid UNIQUE,
    tax_id uuid UNIQUE,
    PRIMARY KEY (plan_id, number),
    FOREIGN KEY (user_id, plan_id) REFERENCES instalment_plans (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, interest_id) REFERENCES transactions (user_id, id)
        ON DELETE SET NULL (interest_id),
    FOREIGN KEY (user_id, tax_id) REFERENCES transactions (user_id, id)
        ON DELETE SET NULL (tax_id)
);

CREATE INDEX instalment_corrections_user_id ON instalment_corrections (user_id);
