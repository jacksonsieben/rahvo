-- The key that encrypts bank session data (spec 02, "Session data").
--
-- One per server, not per person, so this is the only table after `users`
-- without a `user_id`: it holds nothing of anybody's, only the data key, itself
-- encrypted under the master key, which the database never sees.
--
-- Values encrypted under it live in `bytea` columns named `…_sealed`, each with
-- the id of its key; `crates/api/src/vault.rs` lists them for the rotation.
CREATE TABLE data_key (
  -- At most one row.
  one boolean PRIMARY KEY DEFAULT true CHECK (one),
  id uuid NOT NULL,
  -- Nonce (12 bytes), encrypted key (32) and tag (16).
  wrapped bytea NOT NULL CHECK (octet_length(wrapped) = 60),
  created_at timestamptz NOT NULL DEFAULT now()
);
