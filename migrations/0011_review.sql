-- The review queue (docs/spec/03-transfers.md): what the user answers about the
-- transfers Rahvo is unsure of, and the rules that come out of the answers.

-- Money out of an account, known by where it went or by what its description
-- says, is a transfer to another account of the user, or never one. The first
-- that fits a transaction decides, by `position`.
CREATE TABLE rules (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    position integer NOT NULL,
    account_id uuid NOT NULL,
    counterparty_iban text,
    description text,
    action text NOT NULL CHECK (action IN ('transfer', 'expense')),
    to_account_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id),
    CHECK (num_nonnulls(counterparty_iban, description) = 1),
    CHECK ((action = 'transfer') = (to_account_id IS NOT NULL)),
    CHECK (account_id <> to_account_id),
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, to_account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX rules_user_id ON rules (user_id, position);

-- What a rule matched goes with it.
ALTER TABLE transfers
    ADD COLUMN rule_id uuid,
    ADD CHECK ((source = 'rule') = (rule_id IS NOT NULL)),
    ADD FOREIGN KEY (user_id, rule_id) REFERENCES rules (user_id, id) ON DELETE CASCADE;

-- "Wait longer": money that hasn't arrived is not asked about until this day has
-- gone by.
CREATE TABLE transfer_waits (
    debit_tx_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    until_on date NOT NULL,
    FOREIGN KEY (user_id, debit_tx_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE
);

CREATE INDEX transfer_waits_user_id ON transfer_waits (user_id);

-- "No, that account is not mine", of an IBAN that got money in the user's name.
CREATE TABLE declined_ibans (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    iban text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, iban)
);

-- The same as before, and which rule says so.
CREATE OR REPLACE VIEW transfer_sides AS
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
       t.review,
       t.rule_id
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
