-- Edenred meal cards (docs/spec/10-edenred.md): the connection a three-step
-- setup makes, and the account kind of a meal card.

ALTER TABLE connections
    DROP CONSTRAINT connections_provider_check,
    ADD CONSTRAINT connections_provider_check
        CHECK (provider IN ('enablebanking', 'trading212', 'edenred')),
    -- What opens it is in edenred_connections, not in these.
    ADD CONSTRAINT connections_of_edenred CHECK (
        provider <> 'edenred'
        OR (country IS NULL AND environment IS NULL
            AND session_sealed IS NULL AND credentials_sealed IS NULL));

-- A meal card: money the employer loads, spent only on food. Only an Edenred
-- connection makes one.
ALTER TABLE accounts
    DROP CONSTRAINT accounts_kind_check,
    ADD CONSTRAINT accounts_kind_check
        CHECK (kind IN ('checking', 'savings', 'investment', 'credit_card', 'meal_card'));

-- What signs an Edenred connection in, one row per connection. The e-mail is
-- kept as it is, to fill in the form when it must sign in again (spec 10, open
-- decision 3); the password never is. The token and the PIN are encrypted
-- (vault.rs) and null once erased.
CREATE TABLE edenred_connections (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    email text NOT NULL,
    remember_token_sealed bytea,
    pin_sealed bytea,
    -- When the setup last signed it in.
    signed_in_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, id) REFERENCES connections (user_id, id) ON DELETE CASCADE
);

CREATE INDEX edenred_connections_user_email ON edenred_connections (user_id, lower(email));
