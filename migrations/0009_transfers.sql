-- Money between the user's own accounts (docs/spec/03-transfers.md). Everything
-- here interprets the record and never touches it.

-- One movement between two own accounts, by its two sides. Exactly one side may
-- be missing, and `counter_account_id` then says which account it is on: one
-- whose transactions aren't seen, or one where the money hasn't arrived yet.
CREATE TABLE transfers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    debit_tx_id uuid,
    credit_tx_id uuid,
    counter_account_id uuid,
    source text NOT NULL CHECK (source IN ('user', 'rule', 'suggestion')),
    -- How sure the matcher was, in percent, and which matcher it was.
    confidence_pct integer CHECK (confidence_pct BETWEEN 0 AND 100),
    matcher_version integer,
    -- Why it waits for the user's answer. It counts only when this is null.
    review text CHECK (review IN ('unsure', 'ambiguous', 'not_arrived')),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(debit_tx_id, credit_tx_id, counter_account_id) = 2),
    CHECK (debit_tx_id <> credit_tx_id),
    CHECK (source = 'user' OR (confidence_pct IS NOT NULL AND matcher_version IS NOT NULL)),
    CHECK (source <> 'user' OR review IS NULL),
    FOREIGN KEY (user_id, debit_tx_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, credit_tx_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, counter_account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX transfers_user_id ON transfers (user_id);
-- A transaction is in at most one transfer. One the user made stays when its
-- other side is deleted, and the matcher may then find another for this side.
CREATE UNIQUE INDEX transfers_debit_found ON transfers (debit_tx_id) WHERE source <> 'user';
CREATE UNIQUE INDEX transfers_credit_found ON transfers (credit_tx_id) WHERE source <> 'user';
CREATE UNIQUE INDEX transfers_debit_user ON transfers (debit_tx_id) WHERE source = 'user';
CREATE UNIQUE INDEX transfers_credit_user ON transfers (credit_tx_id) WHERE source = 'user';

-- "Not a transfer": two transactions that are no pair, or one that is no money to
-- or from an account. The user said it, so no recompute removes it.
CREATE TABLE transfer_rejections (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    debit_tx_id uuid,
    credit_tx_id uuid,
    counter_account_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(debit_tx_id, credit_tx_id, counter_account_id) = 2),
    UNIQUE NULLS NOT DISTINCT (debit_tx_id, credit_tx_id, counter_account_id),
    FOREIGN KEY (user_id, debit_tx_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, credit_tx_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, counter_account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX transfer_rejections_user_id ON transfer_rejections (user_id);

-- When each user's transfers were last worked out, and by which matcher. Without
-- a row, or with an older one, the server works them out again.
CREATE TABLE transfer_passes (
    user_id uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    matcher_version integer NOT NULL,
    ran_on date NOT NULL
);

-- What one euro was in each currency, as the European Central Bank publishes it
-- every working day, in billionths. Public figures, of no user: only to tell
-- whether two amounts can be one movement.
CREATE TABLE reference_rates (
    day date NOT NULL,
    currency text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    per_euro_billionths bigint NOT NULL CHECK (per_euro_billionths > 0),
    PRIMARY KEY (day, currency)
);

-- Each side of every transfer, as seen from its own transaction. A transfer with
-- a deleted transaction is none.
CREATE VIEW transfer_sides AS
SELECT t.user_id,
       t.id AS transfer_id,
       side.transaction_id,
       side.other_transaction_id,
       side.other_booked_on,
       side.other_account_id,
       -- Where the money went: into savings, it is a saving.
       COALESCE(c.account_id, t.counter_account_id) AS to_account_id,
       -- On its way to an account that would show it.
       COALESCE(t.debit_tx_id IS NOT NULL AND x.connection_id IS NOT NULL AND x.tracked
                AND x.history_start <= d.booked_on, false) AS in_transit,
       t.source,
       t.confidence_pct,
       t.review
FROM transfers t
LEFT JOIN transactions d ON d.id = t.debit_tx_id AND d.user_id = t.user_id
LEFT JOIN transactions c ON c.id = t.credit_tx_id AND c.user_id = t.user_id
LEFT JOIN accounts x ON x.id = t.counter_account_id AND x.user_id = t.user_id
CROSS JOIN LATERAL (
    VALUES
        (t.debit_tx_id, t.credit_tx_id, c.booked_on,
         COALESCE(c.account_id, t.counter_account_id)),
        (t.credit_tx_id, t.debit_tx_id, d.booked_on,
         COALESCE(d.account_id, t.counter_account_id))
) AS side (transaction_id, other_transaction_id, other_booked_on, other_account_id)
WHERE side.transaction_id IS NOT NULL
  AND d.voided_at IS NULL
  AND c.voided_at IS NULL;
