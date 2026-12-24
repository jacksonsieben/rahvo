-- Credit cards (docs/spec/07-credit-cards.md). A statement is never stored: it is
-- worked out from the card's transactions, from the days it closes on, and from
-- what the user moved (`rahvo_domain::card`).

ALTER TABLE accounts DROP CONSTRAINT accounts_kind_check;
ALTER TABLE accounts
    ADD CONSTRAINT accounts_kind_check
        CHECK (kind IN ('checking', 'savings', 'investment', 'credit_card')),
    -- These are settings of a credit card: changing one changes nothing in the
    -- record. The limit is only shown, never part of a total.
    ADD COLUMN credit_limit_minor bigint CHECK (credit_limit_minor >= 0),
    -- A month without that day uses its last one.
    ADD COLUMN closing_day integer CHECK (closing_day BETWEEN 1 AND 31),
    ADD COLUMN due_day integer CHECK (due_day BETWEEN 1 AND 31),
    -- The account that usually pays the statement.
    ADD COLUMN pays_from uuid,
    -- How a card kept by hand is written: each purchase, or each statement as
    -- one transaction of its total.
    ADD COLUMN card_entry text NOT NULL DEFAULT 'purchases'
        CHECK (card_entry IN ('purchases', 'statements')),
    -- The last four digits of its number; the rest is never kept.
    ADD COLUMN card_end text CHECK (card_end ~ '^[0-9]{4}$'),
    ADD CHECK (pays_from <> id),
    ADD FOREIGN KEY (user_id, pays_from) REFERENCES accounts (user_id, id)
        ON DELETE SET NULL (pays_from);

-- The day one statement closed on, when it isn't the usual one. The statement is
-- known by the month of its usual closing date, so it keeps its name wherever
-- the date goes.
CREATE TABLE statement_closings (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    month date NOT NULL CHECK (extract(day FROM month) = 1),
    closes_on date NOT NULL CHECK (closes_on BETWEEN '1970-01-01' AND '2199-12-31'),
    PRIMARY KEY (account_id, month),
    FOREIGN KEY (user_id, account_id) REFERENCES accounts (user_id, id) ON DELETE CASCADE
);

CREATE INDEX statement_closings_user_id ON statement_closings (user_id);

-- The day a transaction counts on, in the month and on a statement. On a credit
-- card it is the day of the purchase, when the bank says it; a date after the
-- booking, or months before it, is no purchase date.
CREATE FUNCTION counts_on(kind text, booked_on date, raw jsonb) RETURNS date
LANGUAGE sql STABLE AS $$
    SELECT CASE
        WHEN kind <> 'credit_card' THEN booked_on
        WHEN raw #>> '{transaction,transaction_date}' ~ '^\d{4}-\d{2}-\d{2}$'
             AND pg_input_is_valid(raw #>> '{transaction,transaction_date}', 'date') THEN
            CASE
                WHEN (raw #>> '{transaction,transaction_date}')::date
                         BETWEEN booked_on - 90 AND booked_on
                    THEN (raw #>> '{transaction,transaction_date}')::date
                ELSE booked_on
            END
        ELSE booked_on
    END
$$;

-- What was paid into a card kept by hand and is only seen leaving the account
-- that paid it. Positive, as it would be on the card.
CREATE VIEW card_payments_out AS
SELECT d.user_id,
       d.id AS transaction_id,
       a.id AS account_id,
       d.booked_on,
       -d.amount_minor AS amount_minor,
       d.description,
       d.counterparty_name
FROM transfer_sides s
JOIN transactions d ON d.id = s.transaction_id AND d.user_id = s.user_id
JOIN accounts a ON a.id = s.to_account_id AND a.user_id = s.user_id
LEFT JOIN transaction_flows f
    ON f.transaction_id = d.id AND f.user_id = d.user_id AND f.source <> 'suggestion'
WHERE a.kind = 'credit_card'
  AND a.by_hand
  AND a.currency = d.currency
  AND d.amount_minor < 0
  AND s.other_transaction_id IS NULL
  AND s.review IS NULL
  -- Called something else since, it is no transfer.
  AND COALESCE(f.flow, 'transfer') = 'transfer';
