-- Investments with Trading 212 (docs/spec/08-investments.md): the connection by
-- API key, and what its syncs keep.

-- A connection is a bank's consent or a Trading 212 key. Only a bank has a
-- country, and only a consent always has an end: a key has one when the person
-- gave it.
ALTER TABLE connections
    DROP CONSTRAINT connections_provider_check,
    ADD CONSTRAINT connections_provider_check
        CHECK (provider IN ('enablebanking', 'trading212')),
    ALTER COLUMN country DROP NOT NULL,
    ALTER COLUMN consent_expires_at DROP NOT NULL,
    -- Real money or the practice account.
    ADD COLUMN environment text CHECK (environment IN ('live', 'demo')),
    -- The key and its secret, encrypted (vault.rs). Null once erased.
    ADD COLUMN credentials_sealed bytea,
    -- What tells the key from another: its last characters, and when it was given.
    ADD COLUMN key_end text,
    ADD COLUMN key_added_at timestamptz,
    -- When the values were last asked for, so the app asks at most once a minute.
    ADD COLUMN value_asked_at timestamptz,
    ADD CONSTRAINT connections_of_a_bank CHECK (
        provider <> 'enablebanking'
        OR (country IS NOT NULL AND consent_expires_at IS NOT NULL
            AND environment IS NULL AND credentials_sealed IS NULL)),
    ADD CONSTRAINT connections_of_trading212 CHECK (
        provider <> 'trading212'
        OR (environment IS NOT NULL AND key_end IS NOT NULL AND key_added_at IS NOT NULL
            AND session_sealed IS NULL));

-- A history read to its end once. Until then a sync reads all of it again, so
-- one that was interrupted leaves no gap.
CREATE TABLE investment_histories (
    account_id uuid NOT NULL,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    history text NOT NULL CHECK (history IN ('transactions', 'dividends', 'orders')),
    read_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, history),
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX investment_histories_user_id ON investment_histories (user_id);

-- A buy or a sell. It moves money between the cash and a holding of the same
-- account, so it is no transaction. Part of the record: insert-only.
CREATE TABLE investment_fills (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    provider_fill_id text NOT NULL,
    provider_order_id text NOT NULL,
    -- TRADE, or a corporate action (STOCK_SPLIT, SPIN_OFF…), as Trading 212 says.
    kind text NOT NULL,
    ticker text NOT NULL,
    isin text,
    name text,
    side text NOT NULL CHECK (side IN ('buy', 'sell')),
    quantity numeric NOT NULL,
    -- Of one share, in the instrument's currency.
    price numeric NOT NULL,
    instrument_currency text,
    -- What it did to the cash, fees and taxes included: negative is money out.
    net_value_minor bigint NOT NULL,
    currency text NOT NULL,
    fx_rate numeric,
    -- The taxes and fees inside the net value, as Trading 212 lists them.
    taxes jsonb NOT NULL DEFAULT '[]',
    filled_at timestamptz NOT NULL,
    raw jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (account_id, provider_fill_id),
    FOREIGN KEY (user_id, account_id, currency)
        REFERENCES accounts (user_id, id, currency) ON DELETE CASCADE
);

CREATE INDEX investment_fills_account ON investment_fills (user_id, account_id, filled_at);

CREATE FUNCTION investment_fills_are_insert_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'investment fills are insert-only'
        USING ERRCODE = 'integrity_constraint_violation';
END;
$$;

CREATE TRIGGER investment_fills_are_insert_only
    BEFORE UPDATE ON investment_fills
    FOR EACH ROW EXECUTE FUNCTION investment_fills_are_insert_only();

-- What each holding was worth when the values were read. The rows of one reading
-- share `fetched_at` with its `balance_snapshots`. Every reading is kept 90 days,
-- then the last one of each day.
CREATE TABLE position_snapshots (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    ticker text NOT NULL,
    isin text,
    name text NOT NULL,
    quantity numeric NOT NULL,
    -- Of one share, in the instrument's currency.
    price numeric NOT NULL,
    instrument_currency text NOT NULL,
    -- In the account's currency, as Trading 212 works them out.
    value_minor bigint NOT NULL,
    cost_minor bigint NOT NULL,
    currency text NOT NULL,
    fetched_at timestamptz NOT NULL,
    UNIQUE (account_id, fetched_at, ticker),
    FOREIGN KEY (user_id, account_id, currency)
        REFERENCES accounts (user_id, id, currency) ON DELETE CASCADE
);

CREATE INDEX position_snapshots_account ON position_snapshots (user_id, account_id, fetched_at);

-- For the cash Trading 212 reports (`balance_type` 'cash'): what it reported
-- minus what the movements since the last match add up to. Zero matches, and the
-- next check counts from there. Null where nothing was checked. `checked_at` is
-- when: what Rahvo stored later was not in that check.
ALTER TABLE balance_snapshots
    ADD COLUMN off_minor bigint,
    ADD COLUMN checked_at timestamptz;

-- A run reads the histories, or only the values; opening the app starts one.
ALTER TABLE sync_runs
    ADD COLUMN job text NOT NULL DEFAULT 'history' CHECK (job IN ('history', 'value')),
    DROP CONSTRAINT sync_runs_trigger_check,
    ADD CONSTRAINT sync_runs_trigger_check
        CHECK (trigger IN ('scheduled', 'on_demand', 'first', 'renewal', 'opened'));
