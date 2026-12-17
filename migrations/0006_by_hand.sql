-- Writing transactions and plan items by hand (issue #30).

-- Whether the user keeps it by hand, so transactions can be written on it. Every
-- account so far was added by hand; the import adds its own with false.
ALTER TABLE accounts ADD COLUMN by_hand boolean NOT NULL DEFAULT true;

-- What an account held at the end of a day, as it was declared or reported
-- (docs/spec/02-import.md). The balance shown is worked out from the latest.
CREATE TABLE balance_snapshots (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    source text NOT NULL CHECK (source IN ('import', 'manual')),
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    reference_date date NOT NULL CHECK (reference_date BETWEEN '1970-01-01' AND '2199-12-31'),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (user_id, account_id, currency)
        REFERENCES accounts (user_id, id, currency) ON DELETE CASCADE
);

CREATE INDEX balance_snapshots_user_id_account_id ON balance_snapshots (user_id, account_id);

-- The record is insert-only, so an edit voids a transaction and writes another
-- that replaces it, and bringing one back writes it again. Following the column
-- back gives its history. Only one can take the place of another.
ALTER TABLE transactions
    ADD COLUMN replaces_id uuid UNIQUE,
    ADD FOREIGN KEY (user_id, replaces_id) REFERENCES transactions (user_id, id) ON DELETE CASCADE,
    ADD CHECK (source = 'manual' OR replaces_id IS NULL);
