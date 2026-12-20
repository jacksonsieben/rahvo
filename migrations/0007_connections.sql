-- Connecting a bank (docs/spec/02-import.md, "Connecting a bank" and "Account
-- identity across sessions").

-- One consent at one bank, through Enable Banking.
CREATE TABLE connections (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    provider text NOT NULL CHECK (provider IN ('enablebanking')),
    -- The bank, as Enable Banking names it, and its country.
    institution text NOT NULL,
    country text NOT NULL CHECK (country ~ '^[A-Z]{2}$'),
    status text NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'expiring', 'expired', 'revoked', 'error')),
    consent_expires_at timestamptz NOT NULL,
    -- The Enable Banking session id, encrypted (vault.rs). Null once erased.
    session_sealed bytea,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id)
);

CREATE INDEX connections_user_id ON connections (user_id);

-- An authorisation started at a bank: the `state` that ties the way back to
-- the user. Only its hash is kept; it is used once, within 15 minutes.
CREATE TABLE connection_starts (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    state_hash bytea NOT NULL UNIQUE,
    institution text NOT NULL,
    country text NOT NULL CHECK (country ~ '^[A-Z]{2}$'),
    expires_at timestamptz NOT NULL,
    used_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX connection_starts_user_id ON connection_starts (user_id);

-- An account of a connection: what finds it again in a later session, and
-- the session's id for it, encrypted (vault.rs).
ALTER TABLE accounts
    ADD COLUMN connection_id uuid,
    ADD COLUMN provider_account_id text,
    ADD COLUMN uid_sealed bytea,
    ADD FOREIGN KEY (user_id, connection_id) REFERENCES connections (user_id, id),
    -- An account of a connection is never kept by hand.
    ADD CHECK (connection_id IS NULL OR NOT by_hand),
    ADD CHECK ((connection_id IS NULL) = (provider_account_id IS NULL));

CREATE UNIQUE INDEX accounts_user_id_provider_account_id
    ON accounts (user_id, provider_account_id);
CREATE INDEX accounts_user_id_connection_id ON accounts (user_id, connection_id);
