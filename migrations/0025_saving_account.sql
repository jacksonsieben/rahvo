-- A saving item of the plan ("put aside each month") says which account the
-- money goes into: transfers into it count against the item. Per version, so a
-- past month keeps the account it had. When the account goes, the item stays.
ALTER TABLE plan_item_versions
    ADD COLUMN account_id uuid,
    ADD CONSTRAINT plan_item_versions_account FOREIGN KEY (user_id, account_id)
        REFERENCES accounts (user_id, id) ON DELETE SET NULL (account_id);
