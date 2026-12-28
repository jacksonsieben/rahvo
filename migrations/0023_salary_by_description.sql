-- A salary the bank names no payer for ("PAGAMENTO DE VENCIMENTO", every month
-- the same) is recognised by its description on the account it arrives on
-- (`rahvo_domain::month::salary::Payer::described`). The description is kept as
-- `description_key` has it: in capitals, without references or numbers.
ALTER TABLE income_sources
    DROP CONSTRAINT income_sources_check,
    ADD COLUMN payer_description text,
    ADD COLUMN payer_account_id uuid,
    ADD CONSTRAINT income_sources_payer_account FOREIGN KEY (user_id, payer_account_id)
        REFERENCES accounts (user_id, id) ON DELETE CASCADE,
    ADD CONSTRAINT income_sources_described
        CHECK ((payer_description IS NULL) = (payer_account_id IS NULL)),
    ADD CONSTRAINT income_sources_payer CHECK (
        payer_name IS NOT NULL OR payer_iban IS NOT NULL OR payer_description IS NOT NULL
    );
