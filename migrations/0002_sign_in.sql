-- Signing in (issue #4).
--
-- A user is a person; how they prove it is an identity, kept apart so that a
-- sign-in with Google or GitHub (issue #19) is one more identity of the same
-- user, not a second user. Today there is one kind: a password.
--
-- The new columns of `users` have defaults so a user can still be created with
-- `DEFAULT VALUES` (the preview data and the tests do).

ALTER TABLE users
    ADD COLUMN name text NOT NULL DEFAULT '',
    -- Trimmed and in lower case (`rahvo_domain::auth::normalize_email`). Null
    -- only for a user created without one.
    ADD COLUMN email text UNIQUE,
    -- The admin runs the server: creates the other users and sets the
    -- instance's settings. The first user is the admin.
    ADD COLUMN is_admin boolean NOT NULL DEFAULT false;

-- How a user signs in.
CREATE TABLE identities (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- 'password' now; a provider's name ('google', 'github') with issue #19.
    provider text NOT NULL,
    -- Who the user is at the provider: their id there. For a password, the
    -- user's own id, so a user has at most one password.
    subject text NOT NULL,
    -- The argon2id hash of the password (PHC string). Only for 'password'.
    secret_hash text,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider, subject),
    CHECK ((provider = 'password') = (secret_hash IS NOT NULL))
);

CREATE INDEX identities_user_id ON identities (user_id);

-- A signed-in device. The browser holds a random token in a cookie; only its
-- SHA-256 is stored, so a copy of the database signs no one in.
CREATE TABLE sessions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);

CREATE INDEX sessions_user_id ON sessions (user_id);
