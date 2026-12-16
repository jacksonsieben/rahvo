-- Signing in with Google, GitHub or an OpenID Connect provider (issue #19).
--
-- A provider's account is one more row of `identities`. `provider` is 'google',
-- 'github' or 'oidc:<issuer>' and `subject` the person's id there, which never
-- changes, unlike their email. The email only serves to link the first time.

-- A user has at most one account of each provider (and one password).
CREATE UNIQUE INDEX identities_user_id_provider ON identities (user_id, provider);

ALTER TABLE users
    -- Whether whoever runs the server gave this user their email (setup, the
    -- admin). Somebody who signs up types any email and Rahvo sends nothing to
    -- it, so that account is not linked by its email: else whoever signed up
    -- first with another person's email would share the account with them.
    ADD COLUMN email_trusted boolean NOT NULL DEFAULT true;

ALTER TABLE sessions
    -- The provider's name as the person saw it ('Google'); null for a password.
    ADD COLUMN signed_in_with text;
