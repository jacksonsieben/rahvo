-- Syncing Edenred meal cards (docs/spec/10-edenred.md, "Sync" and "Errors and
-- status").

ALTER TABLE connections
    DROP CONSTRAINT connections_status_check,
    -- reauth_required: Edenred asks for the code it e-mails again.
    ADD CONSTRAINT connections_status_check
        CHECK (status IN ('active', 'expiring', 'expired', 'revoked', 'error',
                          'reauth_required'));

ALTER TABLE edenred_connections
    -- Since when Edenred sends every call to its maintenance page. It doesn't
    -- count as failing.
    ADD COLUMN maintenance_since timestamptz,
    -- Syncs in a row that got an answer Rahvo doesn't understand.
    ADD COLUMN changed_runs integer NOT NULL DEFAULT 0 CHECK (changed_runs >= 0);

-- Each movement of a meal card carries the balance after it, so a missing one
-- shows: where, and how much it adds up to.
ALTER TABLE account_gaps
    DROP CONSTRAINT account_gaps_reason_check,
    ADD CONSTRAINT account_gaps_reason_check
        CHECK (reason IN ('consent_lapsed', 'not_synced', 'missing_movement')),
    -- What the balances say moved in those days and no transaction explains.
    ADD COLUMN unexplained_minor bigint;

ALTER TABLE sync_runs
    -- In how many places the balances of the movements read don't follow one
    -- another. Null where movements carry no balance.
    ADD COLUMN chain_breaks integer;
