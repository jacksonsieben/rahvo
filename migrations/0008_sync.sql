-- Syncing a connected bank (docs/spec/02-import.md, "Sync", "Multi-currency"
-- and "Errors and limits").

-- When each connection syncs on its own: four slots a day, `sync_offset` minutes
-- past 00:00, 06:00, 12:00 and 18:00 UTC, so a server doesn't call Enable
-- Banking for everybody at once.
ALTER TABLE connections
    ADD COLUMN sync_offset integer NOT NULL DEFAULT floor(random() * 360)::integer
        CHECK (sync_offset BETWEEN 0 AND 359),
    -- When the last scheduled sync and the last one asked for began.
    ADD COLUMN scheduled_at timestamptz,
    ADD COLUMN on_demand_at timestamptz,
    -- When the last sync ended with every account imported.
    ADD COLUMN synced_at timestamptz,
    -- Since when syncs keep failing, and the last reason, for the app. Cleared by
    -- a sync that succeeds.
    ADD COLUMN failing_since timestamptz,
    ADD COLUMN last_error text;

ALTER TABLE accounts
    -- The earliest booked date of its first sync: nothing before it is claimed
    -- to be known. Null until that sync.
    ADD COLUMN history_start date,
    -- A rate limit: not called again before this.
    ADD COLUMN paused_until timestamptz;

-- Each reported balance type is its own row; one of a sync's rows anchors the
-- derived balance. A balance given by hand has no type and is the anchor.
ALTER TABLE balance_snapshots
    ADD COLUMN balance_type text,
    ADD COLUMN anchor boolean NOT NULL DEFAULT true,
    ADD CHECK (source = 'import' OR balance_type IS NULL);

CREATE INDEX balance_snapshots_account ON balance_snapshots (user_id, account_id, reference_date);

-- What the bank reports as not booked yet. Not part of the record: each sync
-- replaces an account's whole set.
CREATE TABLE pending_transactions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    -- The bank's booking date, else the value or transaction date, else the day
    -- it was seen.
    booked_on date NOT NULL CHECK (booked_on BETWEEN '1970-01-01' AND '2199-12-31'),
    value_on date,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    description text NOT NULL DEFAULT '',
    counterparty_name text,
    counterparty_iban text,
    raw jsonb NOT NULL,
    seen_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (user_id, account_id, currency)
        REFERENCES accounts (user_id, id, currency) ON DELETE CASCADE
);

CREATE INDEX pending_transactions_account ON pending_transactions (user_id, account_id);

-- One sync of one account, or of a connection that failed before any account.
-- Kept 90 days, to answer "why is this transaction missing?".
CREATE TABLE sync_runs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    connection_id uuid NOT NULL,
    account_id uuid,
    trigger text NOT NULL CHECK (trigger IN ('scheduled', 'on_demand', 'first', 'renewal')),
    date_from date,
    date_to date,
    started_at timestamptz NOT NULL,
    finished_at timestamptz NOT NULL DEFAULT now(),
    received integer NOT NULL DEFAULT 0,
    inserted integer NOT NULL DEFAULT 0,
    known integer NOT NULL DEFAULT 0,
    pending integer NOT NULL DEFAULT 0,
    -- What the bank reported against what Rahvo derived, at the reported day:
    -- not zero points at a missing or doubled transaction.
    balance_off_minor bigint,
    -- Why it failed, for the app: never an id of the bank.
    error text,
    -- The transactions that could not be read, as they came.
    unread jsonb NOT NULL DEFAULT '[]',
    FOREIGN KEY (user_id, connection_id) REFERENCES connections (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX sync_runs_connection ON sync_runs (user_id, connection_id, finished_at);
