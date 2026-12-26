-- Confirming an account's email with a code sent to it (issue #98).
--
-- Until it is confirmed, an account with an email only signs out, reads who it
-- is and confirms (or corrects) its email: the rest of the API answers 403
-- `email_unconfirmed`. Accounts that exist keep a null `email_confirmed_at`, so
-- they are asked once at their next visit, when the server can send email.

ALTER TABLE users
    -- When the person typed the code sent to `email`; null until then, and
    -- again whenever the email changes.
    ADD COLUMN email_confirmed_at timestamptz;

-- The code waiting to be typed: at most one an account, the last sent. Only its
-- hash is kept, like a session's token.
CREATE TABLE email_codes (
    user_id uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    -- The email it was sent to: a code confirms that one, not one typed later.
    email text NOT NULL,
    code_hash bytea NOT NULL,
    sent_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    -- Wrong codes typed for it; at five it no longer works.
    tries integer NOT NULL DEFAULT 0
);
