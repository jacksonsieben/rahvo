-- The owner of every row (VISION principle 8, spec 01 "User").
--
-- Every table created by a later migration carries
--   user_id uuid NOT NULL REFERENCES users (id)
-- and every query filters on it: no query crosses users. The API's test suite
-- fails when a table lacks the column (crates/api/tests/db.rs).
--
-- Login details (email, password hash, sessions) come with the login issue.
CREATE TABLE users (
    id         uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    created_at timestamptz NOT NULL DEFAULT now()
);
