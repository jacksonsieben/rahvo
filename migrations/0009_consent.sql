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
