-- Personal access tokens (issue #124): created by a person in Settings so whoever
-- helps them can read what Rahvo sees, through the API or an MCP server. A token
-- only reads (`GET`); the API refuses anything else with it.
--
-- Like a session, only the SHA-256 of the token is stored: a copy of the
-- database reads no one's money. A revoked token keeps its row, with its uses,
-- so the person still sees what it did.

CREATE TABLE access_tokens (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- What it is for, as the person wrote it (`rahvo_domain::access_token`).
    name text NOT NULL,
    token_hash bytea NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    -- From 1 to 90 days after its creation.
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    UNIQUE (id, user_id),
    CHECK (expires_at > created_at AND expires_at <= created_at + interval '90 days')
);

CREATE INDEX access_tokens_user_id ON access_tokens (user_id);

-- Every request made with a token: when, and which route. Insert-only. The
-- query string is never kept, nor the token.
CREATE TABLE access_token_uses (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_id uuid NOT NULL,
    used_at timestamptz NOT NULL DEFAULT now(),
    method text NOT NULL,
    path text NOT NULL,
    -- A write the token may not make: answered 403, never run.
    refused boolean NOT NULL,
    FOREIGN KEY (token_id, user_id) REFERENCES access_tokens (id, user_id) ON DELETE CASCADE
);

CREATE INDEX access_token_uses_token ON access_token_uses (token_id, used_at DESC);
