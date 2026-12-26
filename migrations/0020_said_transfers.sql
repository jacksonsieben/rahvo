-- Transfers said by hand (docs/spec/03-transfers.md, "Saying it by hand"): "this
-- one is between my accounts", and rules about money in as well as out.

-- The account the user said is on the other side of a transaction. Its own
-- transaction there is looked for each time the transfers are worked out: until
-- it is found, `counter_account_id` is this same account.
ALTER TABLE transfers
    ADD COLUMN said_account_id uuid,
    ADD CHECK (said_account_id IS NULL OR source = 'user'),
    ADD FOREIGN KEY (user_id, said_account_id) REFERENCES accounts (user_id, id)
        ON DELETE CASCADE;

-- Which way the money goes, as `account_id` sees it. With 'in', `to_account_id`
-- is the account it comes from.
ALTER TABLE rules
    ADD COLUMN way text NOT NULL DEFAULT 'out' CHECK (way IN ('out', 'in'));

-- A `*` now stands for anything. The ones there are the bank's own ("PAYPAL
-- *SHOP"), and meant what a space does.
UPDATE rules SET description = replace(description, '*', ' ') WHERE description LIKE '%*%';

-- What moved on an account kept by hand and shows only on the other side, in a
-- synced account. A credit card has its own (`card_payments_out`).
CREATE VIEW moves_elsewhere AS
SELECT t.user_id,
       t.id AS transaction_id,
       a.id AS account_id,
       t.booked_on,
       -t.amount_minor AS amount_minor
FROM transfer_sides s
JOIN transactions t ON t.id = s.transaction_id AND t.user_id = s.user_id
JOIN accounts a ON a.id = s.other_account_id AND a.user_id = s.user_id
LEFT JOIN transaction_flows f
    ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
WHERE a.by_hand
  AND a.kind <> 'credit_card'
  AND a.currency = t.currency
  AND s.other_transaction_id IS NULL
  AND s.review IS NULL
  -- Called something else since, it is no transfer.
  AND COALESCE(f.flow, 'transfer') = 'transfer';
