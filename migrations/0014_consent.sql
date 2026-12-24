-- Keeping a bank connection alive (docs/spec/02-import.md, "Consent and
-- renewal"): warning, renewal, gaps and removing a connection.

-- The connection this sign-in at the bank renews. Null: it makes a new one.
ALTER TABLE connection_starts
    ADD COLUMN renews uuid,
    ADD FOREIGN KEY (user_id, renews) REFERENCES connections (user_id, id) ON DELETE CASCADE;

ALTER TABLE connections
    -- "Remind me tomorrow": no banner before this.
    ADD COLUMN snoozed_until timestamptz,
    -- When the bank was found to have ended the access before its time.
    ADD COLUMN ended_at timestamptz,
    -- When the user removed it: revoked, its secrets erased, its accounts kept.
    ADD COLUMN removed_at timestamptz;

-- A Trading 212 key erased before this was removed too; when isn't known.
UPDATE connections SET removed_at = now()
WHERE provider = 'trading212' AND credentials_sealed IS NULL;

ALTER TABLE accounts
    -- False: the connection was renewed without this account ("no longer shared").
    ADD COLUMN shared boolean NOT NULL DEFAULT true,
    -- When its last sync ended well: up to then nothing is missing.
    ADD COLUMN synced_at timestamptz;

UPDATE accounts a SET synced_at = (
    SELECT max(r.finished_at) FROM sync_runs r
    WHERE r.user_id = a.user_id AND r.account_id = a.id AND r.error IS NULL);

-- Days an account's bank never gave: a missing week is not a quiet one.
CREATE TABLE account_gaps (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    -- Both days included.
    from_on date NOT NULL,
    to_on date NOT NULL,
    -- The access had ended, or it was there and nothing was read.
    reason text NOT NULL CHECK (reason IN ('consent_lapsed', 'not_synced')),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (from_on <= to_on),
    UNIQUE (account_id, from_on, to_on),
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX account_gaps_account ON account_gaps (user_id, account_id);

-- As in 0011, but money is on its way only to an account still read: not to one
-- no longer shared, nor to one of a removed connection.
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
       COALESCE(t.debit_tx_id IS NOT NULL AND x.tracked AND x.shared
                AND k.id IS NOT NULL AND k.removed_at IS NULL
                AND x.history_start <= d.booked_on, false) AS in_transit,
       t.source,
       t.confidence_pct,
       t.review,
       t.rule_id
FROM transfers t
LEFT JOIN transactions d ON d.id = t.debit_tx_id AND d.user_id = t.user_id
LEFT JOIN transactions c ON c.id = t.credit_tx_id AND c.user_id = t.user_id
LEFT JOIN accounts x ON x.id = t.counter_account_id AND x.user_id = t.user_id
LEFT JOIN connections k ON k.id = x.connection_id AND k.user_id = x.user_id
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
