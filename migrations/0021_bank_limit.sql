-- The limit the bank gives of a card, apart from the one the user types, which
-- wins (docs/spec/07-credit-cards.md). `credit_limit_minor` is now only the
-- user's: without it the bank's is shown.
ALTER TABLE accounts
    ADD COLUMN bank_limit_minor bigint CHECK (bank_limit_minor >= 0);

-- Until now both were one column, which each new session with the bank wrote
-- over: on a card of a bank it is taken as the bank's.
UPDATE accounts SET bank_limit_minor = credit_limit_minor, credit_limit_minor = NULL
WHERE kind = 'credit_card' AND NOT by_hand;
