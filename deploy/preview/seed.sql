-- Fake data for the preview image (Dockerfile target `preview`), loaded after
-- the API has applied the migrations. Everything here is invented; it must run
-- again without harm (a restart loads it again).
--
-- Money is dated back from today, so each user below always sees the same state
-- of the month. A restart writes it again: what was changed by hand is gone.
-- `crates/api/tests/month.rs` loads this file and checks every state.
--
-- It grows with the schema: each feature that adds tables adds its fake rows
-- here. Enable Banking and Trading 212 are pretend too
-- (`crates/api/examples/preview_bank.rs` and `preview_trading212.rs`).

-- The preview user. A fixed id, so links and tests can name it.
INSERT INTO users (id, created_at)
VALUES ('00000000-0000-4000-8000-000000000001', '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO NOTHING;

-- The preview user signs in with alex@example.com and the password
-- `rahvo preview only`. Both are invented and public on purpose: a preview holds
-- only fake data. The hash is argon2id of that password
-- (crates/api/src/auth/password.rs checks that it still verifies).
UPDATE users
SET name = 'Alex Doe', email = 'alex@example.com', is_admin = true
WHERE id = '00000000-0000-4000-8000-000000000001';

INSERT INTO identities (user_id, provider, subject, secret_hash)
VALUES (
    '00000000-0000-4000-8000-000000000001',
    'password',
    '00000000-0000-4000-8000-000000000001',
    '$argon2id$v=19$m=19456,t=2,p=1$hrfCSpja+EZQ3kEuz8CaEg$MIzcjBeOGiKm2VbWBCTLShXH9XRl+D2g4G8/Irx7dOk'
)
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- One more user for each state of the month screen (docs/design/month), all with
-- the same password as Alex:
--
--   alex@     the month under way: €112.70 free now
--   over@     over the plan, and heavier than usual: -€113.50
--   late@     the salary is late and a bill is missing
--   calendar@ calendar months, and a salary to confirm
--   close@    payday: the month before has just closed at -€80.00
--   new@      nothing yet
--   transfers@ money between six accounts of one person: see fake_transfers
--   cards@    a statement that just closed, and a card kept by hand: see fake_card
--   revolving@ a statement paid in part, past its due day
--   overdue@  two statements nobody paid
--   invest@   two Trading 212 accounts: see fake_investments
--   instalments@ purchases in instalments, and payments of statements: see
--             fake_instalments
--   nocard@   pays a card Rahvo knows nothing about: it is an expense
--   interest@ purchases in fixed payments with interest: see fake_interest
--   poupeup@  savings her bank tells nothing about, on an account kept by hand:
--             see fake_savings
--   vencimento@ a salary her bank names no payer for: only "PAGAMENTO DE
--             VENCIMENTO" and a reference, to confirm; see fake_unnamed_salary
--   history@  a plan that began two closed months ago, and four imported months
--             before it, where the rent is unplanned
--   broker@   one deposit at a broker and two transfers out to savings kept by
--             hand, all of the same amount: see fake_broker
--   suggest@  payments that repeat and are not in the plan: see fake_repeating
--
-- And for each state of a bank connection (docs/spec/02-import.md, "Consent and
-- renewal"):
--
--   alex@     active
--   over@     the access ends in 9 days
--   late@     the access ended 5 days ago
--   calendar@ days the bank never gave, on "Savings account", and an account no
--             longer shared
INSERT INTO users (id, name, email)
VALUES
    ('00000000-0000-4000-8000-000000000002', 'Olive Over', 'over@example.com'),
    ('00000000-0000-4000-8000-000000000003', 'Leo Late', 'late@example.com'),
    ('00000000-0000-4000-8000-000000000004', 'Cora Calendar', 'calendar@example.com'),
    ('00000000-0000-4000-8000-000000000005', 'Cleo Close', 'close@example.com'),
    ('00000000-0000-4000-8000-000000000006', 'Nico New', 'new@example.com'),
    ('00000000-0000-4000-8000-000000000007', 'Tess Transfer', 'transfers@example.com'),
    ('00000000-0000-4000-8000-000000000008', 'Carla Card', 'cards@example.com'),
    ('00000000-0000-4000-8000-000000000009', 'Rita Revolving', 'revolving@example.com'),
    ('00000000-0000-4000-8000-000000000010', 'Oscar Overdue', 'overdue@example.com'),
    ('00000000-0000-4000-8000-000000000011', 'Ivy Invest', 'invest@example.com'),
    ('00000000-0000-4000-8000-000000000012', 'Ines Instalment', 'instalments@example.com'),
    ('00000000-0000-4000-8000-000000000013', 'Nadia Nocard', 'nocard@example.com')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;

INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT u.id, 'password', u.id::text, alex.secret_hash
FROM users u, identities alex
WHERE u.id BETWEEN '00000000-0000-4000-8000-000000000002'
               AND '00000000-0000-4000-8000-000000000013'
  AND alex.provider = 'password'
  AND alex.subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- All of them confirmed their email long ago (issue #98): the preview sends
-- email, to its pretend mailbox, so an account not confirmed is asked first.
UPDATE users SET email_confirmed_at = '2026-01-01T00:00:00Z'
WHERE id BETWEEN '00000000-0000-4000-8000-000000000001'
             AND '00000000-0000-4000-8000-000000000013'
  AND email_confirmed_at IS NULL;

-- Uma signed up and hasn't confirmed her email yet: she signs in to the screen
-- that asks for the code, which goes to /preview-mailbox/. Each start puts her
-- back there, with the same password as Alex.
INSERT INTO users (id, name, email)
VALUES ('00000000-0000-4000-8000-000000000014', 'Uma Unconfirmed', 'unconfirmed@example.com')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
-- Back to her address, unless someone signed up with it after she changed it.
UPDATE users SET email = 'unconfirmed@example.com'
WHERE id = '00000000-0000-4000-8000-000000000014'
  AND NOT EXISTS (SELECT 1 FROM users WHERE email = 'unconfirmed@example.com');
UPDATE users SET email_trusted = false, email_confirmed_at = NULL
WHERE id = '00000000-0000-4000-8000-000000000014';
DELETE FROM email_codes WHERE user_id = '00000000-0000-4000-8000-000000000014';
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000014', 'password',
       '00000000-0000-4000-8000-000000000014', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Paula puts money aside at her bank, which tells only of her current account.
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000015', 'Paula Poupa', 'poupeup@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000015', 'password',
       '00000000-0000-4000-8000-000000000015', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Iris pays her purchases in fixed payments, with interest inside.
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000016', 'Iris Interest', 'interest@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000016', 'password',
       '00000000-0000-4000-8000-000000000016', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Vera's bank names nobody on her salary.
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000017', 'Vera Vencimento', 'vencimento@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000017', 'password',
       '00000000-0000-4000-8000-000000000017', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Bruno's bank offers a deposit at his broker as the other side of two
-- transfers to his savings (issue #122).
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000018', 'Bruno Broker', 'broker@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000018', 'password',
       '00000000-0000-4000-8000-000000000018', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Hugo imported months from before he had a plan (issue #136).
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000019', 'Hugo History', 'history@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000019', 'password',
       '00000000-0000-4000-8000-000000000019', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Rita has plan items that don't come every month (issue #138).
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000020', 'Rita Recurring', 'recurring@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000020', 'password',
       '00000000-0000-4000-8000-000000000020', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

-- Sofia pays some things again and again that are not in her plan (issue #139).
INSERT INTO users (id, name, email, email_confirmed_at)
VALUES ('00000000-0000-4000-8000-000000000021', 'Sofia Suggest', 'suggest@example.com',
        '2026-01-01T00:00:00Z')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT '00000000-0000-4000-8000-000000000021', 'password',
       '00000000-0000-4000-8000-000000000021', secret_hash
FROM identities
WHERE provider = 'password' AND subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

BEGIN;

TRUNCATE categories, hidden_categories, connections, connection_starts, accounts, plan_items, income_sources, declined_payers,
    declined_recurring,
    declined_ibans,
    period_starts, period_carries, transfer_passes, reference_rates CASCADE;

-- One booked transaction, unless its day hasn't come. `item` is the plan item it
-- is linked to, by name.
CREATE OR REPLACE FUNCTION pg_temp.fake_tx(
    who uuid, booked date, amount bigint, payer text, item text DEFAULT NULL,
    what text DEFAULT NULL
) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    tx uuid := gen_random_uuid();
BEGIN
    IF booked > current_date THEN
        RETURN;
    END IF;
    INSERT INTO transactions
        (id, user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name, counterparty_iban)
    SELECT tx, who, a.id, a.currency, 'import', tx::text, booked, amount, payer, payer,
           -- The one the bank tells: a suggestion that goes by it is sure.
           CASE payer WHEN 'Example Mobile' THEN 'PT50000000000000000000802' END
    FROM accounts a
    WHERE a.user_id = who AND NOT a.by_hand AND a.kind <> 'credit_card';
    IF what IS NOT NULL THEN
        INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
        VALUES (tx, who, what, 'rule');
    END IF;
    IF item IS NOT NULL THEN
        INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
        SELECT tx, who, v.plan_item_id, 'rule'
        FROM plan_item_versions v WHERE v.user_id = who AND v.name = item;
    END IF;
END;
$$;

-- `total` spent from an envelope in `times` payments, one every other day.
CREATE OR REPLACE FUNCTION pg_temp.fake_spending(
    who uuid, first date, total bigint, times integer, item text, shop text
) RETURNS void LANGUAGE sql AS $$
    SELECT pg_temp.fake_tx(
        who, first + (n % 20), -(total / times + CASE n WHEN 0 THEN total % times ELSE 0 END),
        shop, item
    )
    FROM generate_series(0, times - 1) AS n;
$$;

-- The plan's fixed and saving items, each `day` days into the month.
CREATE OR REPLACE FUNCTION pg_temp.fake_plan() RETURNS TABLE (
    place integer, type text, name text, amount bigint, day integer, shop text
) LANGUAGE sql AS $$
    VALUES
        (1, 'fixed', 'Rent', 85000, 4, 'Example Homes'),
        (2, 'fixed', 'Electricity and water', 14000, 6, 'City Utilities'),
        (3, 'fixed', 'Phone', 2500, 8, 'Example Mobile'),
        (4, 'fixed', 'Transport pass', 5500, 11, 'City Transport'),
        (5, 'fixed', 'Gym', 3500, 18, 'Example Gym'),
        (6, 'fixed', 'Streaming', 1500, 21, 'Example Video'),
        (7, 'fixed', 'Home insurance', 12000, 25, 'Example Insurance'),
        (8, 'saving', 'Wise Jar', 20000, 1, 'Wise Jar'),
        (9, 'saving', 'Emergency fund', 10000, 23, 'Emergency fund'),
        (10, 'variable', 'Groceries', 40000, NULL, NULL),
        (11, 'variable', 'Eating out', 12000, NULL, NULL),
        (12, 'variable', 'Transport', 6000, NULL, NULL),
        (13, 'variable', 'Personal', 8000, NULL, NULL);
$$;

-- A user whose open month started on `start`, with the plan and `closed` months
-- before it, the last of them closed at -€80.00. The item named `undated` has no
-- due day: Rahvo finds its usual day from its past payments.
CREATE OR REPLACE FUNCTION pg_temp.fake_history(
    who uuid, start date, payday date, closed integer, undated text DEFAULT ''
) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    month date;
    bill record;
BEGIN
    -- Connected two months ago, at a bank of the preview's pretend Enable
    -- Banking. It has no session, so nothing reads this bank until it is renewed:
    -- there, "Allow my main account" gives this same account.
    WITH connection AS (
        INSERT INTO connections (user_id, provider, institution, country, consent_expires_at,
                                 created_at)
        VALUES (who, 'enablebanking', 'Banco Exemplo', 'PT', now() + interval '120 days',
                now() - interval '60 days')
        RETURNING id
    )
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, iban, synced_at)
    SELECT who, 'Main account', 'checking', 'EUR', false, id, 'preview-main',
           'PT50000000000000000000099', now()
    FROM connection;

    FOR bill IN SELECT * FROM pg_temp.fake_plan() LOOP
        WITH item AS (
            INSERT INTO plan_items (user_id, type, created_at)
            VALUES (who, bill.type, '2026-01-01T00:00:00Z'::timestamptz
                                        + bill.place * interval '1 minute')
            RETURNING id
        )
        INSERT INTO plan_item_versions
            (plan_item_id, user_id, applies_from, name, amount_minor, due_day)
        SELECT id, who, (start - closed * interval '1 month')::date, bill.name, bill.amount,
               CASE WHEN bill.name <> undated
                    THEN extract(day FROM start + bill.day)::integer END
        FROM item;
    END LOOP;

    PERFORM pg_temp.fake_tx(who, payday, 245000, 'Northwind Ltd');
    FOR ago IN 1..closed LOOP
        month := (start - ago * interval '1 month')::date;
        PERFORM pg_temp.fake_tx(
            who, (payday - ago * interval '1 month')::date, 245000, 'Northwind Ltd');
        -- The gym was never paid in the last one.
        PERFORM pg_temp.fake_tx(
            who, month + p.day, -p.amount, p.shop, p.name,
            CASE p.type WHEN 'saving' THEN 'saving' END)
        FROM pg_temp.fake_plan() p
        WHERE p.type <> 'variable' AND NOT (ago = 1 AND p.name = 'Gym');

        IF ago = 1 THEN
            PERFORM pg_temp.fake_spending(who, month + 1, 45500, 19, 'Groceries', 'Corner Market');
            PERFORM pg_temp.fake_spending(who, month + 2, 14150, 7, 'Eating out', 'Blue Cafe');
            PERFORM pg_temp.fake_spending(who, month + 3, 4130, 5, 'Transport', 'City Transport');
            PERFORM pg_temp.fake_spending(who, month + 5, 5100, 3, 'Personal', 'Example Shop');
            PERFORM pg_temp.fake_tx(who, month + 9, -22000, 'Dentist');
            PERFORM pg_temp.fake_tx(who, month + 16, -9640, 'Train tickets');
            PERFORM pg_temp.fake_tx(who, month + 20, -2280, 'Pharmacy');
            PERFORM pg_temp.fake_tx(who, month + 24, -3200, 'Concert');
        ELSE
            -- The others closed at €35.00, and only the one before the last
            -- carried it on.
            PERFORM pg_temp.fake_spending(who, month + 1, 40000, 16, 'Groceries', 'Corner Market');
            PERFORM pg_temp.fake_spending(who, month + 2, 12000, 6, 'Eating out', 'Blue Cafe');
            PERFORM pg_temp.fake_spending(who, month + 3, 6000, 5, 'Transport', 'City Transport');
            PERFORM pg_temp.fake_spending(who, month + 5, 8000, 4, 'Personal', 'Example Shop');
            PERFORM pg_temp.fake_tx(who, month + 9, -15000, 'Weekend trip');
            PERFORM pg_temp.fake_tx(who, month + 26, -6500, 'Shoes');
            IF ago > 2 THEN
                INSERT INTO period_carries (user_id, day, carry)
                VALUES (who, month + 14, 'nothing');
            END IF;
        END IF;
    END LOOP;
END;
$$;

-- The items of docs/design/recurring, in a month that started on `start`, three
-- weeks ago: the insurance falls next month with €385.00 of €420.00 put aside, the
-- domain in three months, the barber came two days ago, and the dentist is in
-- three days. The vet was three days ago and isn't paid in the plan: a payment
-- that may be it is outside it.
CREATE OR REPLACE FUNCTION pg_temp.fake_recurring(who uuid, start date)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    one record;
BEGIN
    FOR one IN SELECT * FROM (VALUES
        (1, 'Car insurance', 42000, 10, 'every_months', 12, NULL::integer,
         (start + interval '1 month')::date + 15, true),
        (2, 'Website domain', 1500, 8, 'every_months', 12, NULL,
         (start + interval '3 months')::date + 15, true),
        (3, 'Barber', 2200, 6, 'about_weeks', 6, 8, current_date - 203, false),
        (4, 'Dentist', 9000, 0, 'once', NULL, NULL, current_date + 3, false),
        (5, 'Vet', 6000, 0, 'once', NULL, NULL, current_date - 3, false)
    ) AS t (place, name, amount, months, repeat, every, until, on_day, spread) LOOP
        WITH item AS (
            INSERT INTO plan_items (user_id, type, created_at)
            VALUES (who, 'fixed', '2026-01-02T00:00:00Z'::timestamptz
                                      + one.place * interval '1 minute')
            RETURNING id
        )
        INSERT INTO plan_item_versions
            (plan_item_id, user_id, applies_from, name, amount_minor, repeat, repeat_every,
             repeat_to, repeat_on, spread)
        SELECT id, who, (start - one.months * interval '1 month')::date, one.name, one.amount,
               one.repeat, one.every, one.until, one.on_day, one.spread
        FROM item;
    END LOOP;
    PERFORM pg_temp.fake_tx(who, current_date - ago, -2200, 'Example Barber', 'Barber')
    FROM unnest(ARRAY[154, 105, 49, 2]) AS ago;
    PERFORM pg_temp.fake_tx(who, current_date - 1, -6400, 'Example Vet');
END;
$$;

-- What Review suggests for the plan (docs/design/recurring/suggest.html): the
-- barber about every 6 to 8 weeks, the last time two days ago, a web registry
-- twice, 54 weeks apart, and a subscription every month. The bookshop is as
-- regular, but never at a similar price: it is not suggested.
CREATE OR REPLACE FUNCTION pg_temp.fake_repeating(who uuid, start date)
RETURNS void LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_temp.fake_tx(who, current_date - ago, -amount, 'Neighbourhood Barber')
    FROM (VALUES (154, 2000), (105, 2000), (49, 2200), (2, 2200)) AS t (ago, amount);
    PERFORM pg_temp.fake_tx(who, current_date - 638, -1400, 'Example Web Registry');
    PERFORM pg_temp.fake_tx(who, current_date - 260, -1500, 'Example Web Registry');
    PERFORM pg_temp.fake_tx(
        who, (current_date - 5 - ago * interval '1 month')::date, -299, 'Example Cloud')
    FROM generate_series(0, 3) AS ago;
    PERFORM pg_temp.fake_tx(who, current_date - ago, -amount, 'Example Bookshop')
    FROM (VALUES (90, 1200), (60, 3150), (30, 1890), (3, 890)) AS t (ago, amount);
    -- What was spent before the first salary is not taken into her months.
    INSERT INTO period_carries (user_id, day, carry)
    VALUES (who, (start - interval '2 months')::date - 3, 'nothing');
END;
$$;

-- A salary the bank names no payer for (issue #125): on the 28th of the last
-- four months, as "PAGAMENTO DE VENCIMENTO" with a reference that changes every
-- month, and no name nor IBAN. A credit with the same words and a far smaller
-- amount is not the salary. Some spending, on a "Current account" kept by hand.
-- No salary is confirmed: the month suggests it.
CREATE OR REPLACE FUNCTION pg_temp.fake_unnamed_salary(who uuid)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    account uuid;
    payday date;
BEGIN
    INSERT INTO accounts (user_id, name, kind, currency, by_hand)
    VALUES (who, 'Current account', 'checking', 'EUR', true)
    RETURNING id INTO account;
    FOR ago IN 0..4 LOOP
        payday := (date_trunc('month', current_date) - ago * interval '1 month')::date + 27;
        CONTINUE WHEN payday > current_date;
        INSERT INTO transactions
            (user_id, account_id, currency, source, booked_on, amount_minor, description)
        VALUES
            (who, account, 'EUR', 'manual', payday, 182000 + ago * 500,
             'PAGAMENTO DE VENCIMENTO ' || to_char(payday, 'YYYYMM') || '/00'
                 || (ago + 41)::text),
            (who, account, 'EUR', 'manual', payday - 5, -4200, 'Corner Market');
    END LOOP;
    INSERT INTO transactions
        (user_id, account_id, currency, source, booked_on, amount_minor, description)
    VALUES (who, account, 'EUR', 'manual', current_date - 40, 15000,
            'PAGAMENTO DE VENCIMENTO 0007');
END;
$$;

-- "Yes, it is my salary", said on `payday`.
CREATE OR REPLACE FUNCTION pg_temp.fake_main_income(who uuid, payday date)
RETURNS void LANGUAGE sql AS $$
    INSERT INTO income_sources
        (user_id, is_main, payer_name, currency, expected_minor, expected_day, window_days,
         confirmed_on)
    VALUES (who, true, 'Northwind Ltd', 'EUR', 245000, extract(day FROM payday)::integer, 1,
            payday);
$$;

-- The bills of the month that started on `start`, up to today, without `unpaid`.
CREATE OR REPLACE FUNCTION pg_temp.fake_bills(who uuid, start date, unpaid text DEFAULT '')
RETURNS void LANGUAGE sql AS $$
    SELECT pg_temp.fake_tx(
        who, start + p.day,
        -CASE p.name WHEN 'Electricity and water' THEN 13240 ELSE p.amount END,
        p.shop, p.name, CASE p.type WHEN 'saving' THEN 'saving' END
    )
    FROM pg_temp.fake_plan() p
    WHERE p.type <> 'variable' AND p.name <> unpaid;
$$;

-- What every month under way has outside its bills.
CREATE OR REPLACE FUNCTION pg_temp.fake_extras(who uuid, start date)
RETURNS void LANGUAGE sql AS $$
    SELECT pg_temp.fake_spending(who, start + 4, 14150, 6, 'Eating out', 'Blue Cafe');
    SELECT pg_temp.fake_tx(who, start + 7, -1890, 'Pharmacy');
    SELECT pg_temp.fake_tx(who, start + 10, -2400, 'Bookshop');
    SELECT pg_temp.fake_tx(who, start + 12, 4500, 'Marketplace sale');
    SELECT pg_temp.fake_tx(who, start + 15, -3900, 'Birthday gift');
    -- Alex wrote this one by hand: see fake_cash.
    SELECT pg_temp.fake_tx(who, start + 19, -650, 'Parking')
    WHERE who <> '00000000-0000-4000-8000-000000000001';
$$;

-- An account kept by hand: €50.00 declared, €60.00 withdrawn into it, a parking
-- ticket written and then edited, and flowers that were deleted. It leaves
-- €103.50, and the month as fake_extras leaves everyone else's.
CREATE OR REPLACE FUNCTION pg_temp.fake_cash(who uuid) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    cash uuid := gen_random_uuid();
    withdrawal uuid := gen_random_uuid();
    parking uuid := gen_random_uuid();
    noon timestamptz := current_date + interval '12 hours';
BEGIN
    INSERT INTO accounts (id, user_id, name, kind, currency, created_at)
    VALUES (cash, who, 'Cash', 'checking', 'EUR', clock_timestamp());
    INSERT INTO balance_snapshots
        (user_id, account_id, source, amount_minor, currency, reference_date, created_at)
    VALUES (who, cash, 'manual', 5000, 'EUR', current_date - 5, noon - interval '5 days');

    PERFORM pg_temp.fake_tx(who, current_date - 4, -6000, 'Cash withdrawal', NULL, 'transfer');
    INSERT INTO transactions
        (id, user_id, account_id, currency, source, booked_on, amount_minor, description,
         created_at, voided_at, replaces_id)
    VALUES
        (withdrawal, who, cash, 'EUR', 'manual', current_date - 4, 6000, 'Cash withdrawal',
         noon - interval '4 days', NULL, NULL),
        (gen_random_uuid(), who, cash, 'EUR', 'manual', current_date - 3, -2200, 'Flowers',
         noon - interval '3 days', noon - interval '2 days', NULL),
        (parking, who, cash, 'EUR', 'manual', current_date - 2, -850, 'Parking',
         noon - interval '2 days', noon - interval '1 day', NULL),
        (gen_random_uuid(), who, cash, 'EUR', 'manual', current_date - 2, -650, 'Parking',
         noon - interval '1 day', NULL, parking);
    INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
    VALUES (withdrawal, who, 'transfer', 'user');
END;
$$;

-- Money put aside in PoupeUp and taken back from it, known only by what the
-- current account says (issue #105). Nothing is a transfer until it is said: by
-- hand, or by a rule each way ("TRF P PoupeUp*", "TRF DE PoupeUp*"). PoupeUp is
-- a savings account, and the month before this one gave back more than it took
-- (issue #123): €1,500.00 of what it held before paid for the flights. Said with
-- the rules, that is taken from savings, and last month still ends even.
CREATE OR REPLACE FUNCTION pg_temp.fake_savings(who uuid) RETURNS void LANGUAGE sql AS $$
    WITH connection AS (
        INSERT INTO connections (user_id, provider, institution, country, consent_expires_at,
                                 created_at)
        VALUES (who, 'enablebanking', 'Banco Exemplo', 'PT', now() + interval '120 days',
                now() - interval '60 days')
        RETURNING id
    )
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, iban, history_start, synced_at)
    SELECT who, 'Current', 'checking', 'EUR', false, id, 'preview-savings-current',
           'PT50000000000000000000915', current_date - 60, now()
    FROM connection;
    -- Given 30 days ago: what moved since is worked out.
    WITH savings AS (
        INSERT INTO accounts (user_id, name, kind, currency, created_at)
        VALUES (who, 'PoupeUp', 'savings', 'EUR', now() + interval '1 second')
        RETURNING id
    )
    INSERT INTO balance_snapshots
        (user_id, account_id, source, amount_minor, currency, reference_date)
    SELECT who, id, 'manual', 100000, 'EUR', current_date - 30 FROM savings;
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name)
    SELECT who, a.id, 'EUR', 'import', 'preview-savings-' || t.place, current_date - t.ago,
           t.amount, t.text, t.party
    FROM (VALUES
        (11, 51, 245000, 'Salary', 'Northwind Ltd'),
        (12, 50, -120000, 'Rent', 'Example Homes'),
        (13, 48, -45000, 'Groceries', 'Corner Market'),
        (14, 46, -80000, 'TRF P PoupeUp Ferias', NULL),
        (15, 40, 150000, 'TRF DE PoupeUp Ferias', NULL),
        (16, 39, -150000, 'Holiday flights', 'Example Air'),
        (1, 21, 245000, 'Salary', 'Northwind Ltd'),
        (2, 19, -30000, 'TRF P PoupeUp Ferias', NULL),
        (3, 15, -6240, 'Groceries', 'Corner Market'),
        (4, 12, -10000, 'TRF P PoupeUpCarro 0042', NULL),
        (5, 8, 5000, 'TRF DE PoupeUp Ferias', NULL),
        (6, 6, -2500, 'TRF P Rui', 'Rui Friend'),
        (7, 3, 2500, 'TRF DE PoupeUpCarro 0051', NULL)
    ) AS t (place, ago, amount, text, party)
    JOIN accounts a ON a.user_id = who AND a.name = 'Current';
$$;

-- €500.00 in at the broker, and twice €500.00 out of Current, each to savings
-- kept by hand that its description names (one without its accent). Review
-- asks which of the two is the deposit's other side, and neither is.
CREATE OR REPLACE FUNCTION pg_temp.fake_broker(who uuid) RETURNS void LANGUAGE sql AS $$
    WITH connection AS (
        INSERT INTO connections (user_id, provider, institution, country, consent_expires_at,
                                 created_at)
        VALUES (who, 'enablebanking', 'Banco Exemplo', 'PT', now() + interval '120 days',
                now() - interval '60 days')
        RETURNING id
    )
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, iban, history_start, created_at, synced_at)
    SELECT who, a.name, 'checking', 'EUR', false, connection.id, 'preview-broker-' || a.place,
           a.iban, current_date - 60, now() + a.place * interval '1 second', now()
    FROM connection,
         (VALUES (1, 'Current', 'PT50000000000000000000917'), (2, 'Broker', NULL))
             AS a (place, name, iban);
    INSERT INTO accounts (user_id, name, kind, currency, created_at)
    VALUES (who, 'Mealheiro', 'savings', 'EUR', now() + interval '3 seconds'),
           (who, 'Fundo de Emergência', 'savings', 'EUR', now() + interval '4 seconds');
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name)
    SELECT who, a.id, 'EUR', 'import', 'preview-broker-tx-' || t.place, current_date - t.ago,
           t.amount, t.text, t.party
    FROM (VALUES
        (1, 'Current', 21, 245000, 'Salary', 'Northwind Ltd'),
        (2, 'Current', 3, -50000, 'TRF P PoupeUp - Mealheiro', NULL),
        (3, 'Current', 3, -50000, 'TRF P PoupeUp - Fundo de Emergencia', NULL),
        (4, 'Broker', 3, 50000, 'Deposit', NULL)
    ) AS t (place, name, ago, amount, text, party)
    JOIN accounts a ON a.user_id = who AND a.name = t.name;
$$;

-- The examples of docs/spec/03-transfers.md, on accounts of one person. The
-- server matches them within half a minute of loading this file, as it does for
-- anybody whose transfers were never matched:
--
--   10 days ago  €500.00 Main -> Everyday, by IBAN: a transfer
--    9 days ago  €75.00 to Everyday that never arrived: not counted as one yet
--    8 days ago  twice €50.00 Main -> Wallet, by name only: not sure enough
--    6 days ago  twice €45.00, one to a friend, and one €45.00 into the Wallet
--    5 days ago  €30.00 Wallet -> Jar, by reference: a saving
--    4 days ago  €200.00 -> R$1,236.40 inside the Wallet, by reference and rate
--    3 days ago  R$3,000.00 to Caixa, an own account no bank connection shows
--    2 days ago  €1,000.00 to Everyday, still on its way
--
-- And what only Review can settle, besides the €75.00 and the €50.00s:
--
--    7 days ago  €120.00 in Tess's name to an account Rahvo doesn't know
--    3 days ago  twice €40.00, a gift and a top-up, and one €40.00 in the Wallet
CREATE OR REPLACE FUNCTION pg_temp.fake_transfers(who uuid) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    connection uuid;
    main CONSTANT text := 'PT50000000000000000000370';
    everyday CONSTANT text := 'PT50000000000000000000478';
    caixa CONSTANT text := 'BR0000000000000000000000586';
    unknown CONSTANT text := 'PT50000000000000000001234';
BEGIN
    INSERT INTO connections (user_id, provider, institution, country, consent_expires_at,
                             created_at)
    VALUES (who, 'enablebanking', 'Banco Exemplo', 'PT', now() + interval '120 days',
            now() - interval '60 days')
    RETURNING id INTO connection;
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, iban, history_start, created_at)
    SELECT who, a.name, a.kind, a.currency, false, connection, 'preview-transfers-' || a.place,
           a.iban, current_date - 60, now() + a.place * interval '1 second'
    FROM (VALUES
        (1, 'Main', 'checking', 'EUR', main),
        (2, 'Everyday', 'checking', 'EUR', everyday),
        (3, 'Wallet EUR', 'checking', 'EUR', NULL),
        (4, 'Wallet BRL', 'checking', 'BRL', NULL),
        (5, 'Jar', 'savings', 'EUR', NULL)
    ) AS a (place, name, kind, currency, iban);
    INSERT INTO accounts (user_id, name, kind, currency, iban, created_at)
    VALUES (who, 'Caixa', 'checking', 'BRL', caixa, now() + interval '6 seconds');

    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name, counterparty_iban, raw)
    SELECT who, a.id, a.currency, 'import', 'preview-transfer-' || t.place, current_date - t.ago,
           t.amount, t.text, t.party, t.iban,
           jsonb_build_object('transaction', jsonb_build_object('entry_reference', t.reference))
    FROM (VALUES
        (1, 'Main', 21, 245000, 'Salary', 'Northwind Ltd', NULL, NULL),
        (2, 'Main', 12, -5430, 'Groceries', 'Corner Market', NULL, NULL),
        (3, 'Main', 10, -50000, 'To Everyday', 'Tess Transfer', everyday, NULL),
        (4, 'Everyday', 10, 50000, 'From Main', 'Tess Transfer', main, NULL),
        (5, 'Main', 9, -7500, 'Never arrived', 'Tess Transfer', everyday, NULL),
        (6, 'Main', 8, -5000, 'Wallet top-up', NULL, NULL, NULL),
        (7, 'Main', 8, -5000, 'Wallet top-up', NULL, NULL, NULL),
        (8, 'Wallet EUR', 8, 5000, 'Money added', 'TRANSFER, TESS', NULL, NULL),
        (9, 'Wallet EUR', 8, 5000, 'Money added', 'TRANSFER, TESS', NULL, NULL),
        (10, 'Main', 6, -4500, 'Dinner, thanks', 'Rui Friend', 'PT50000000000000000000694', NULL),
        (11, 'Main', 6, -4500, 'Top-up', NULL, NULL, NULL),
        (12, 'Wallet EUR', 6, 4500, 'Money added', NULL, NULL, NULL),
        (13, 'Wallet EUR', 5, -3000, 'To Jar', NULL, NULL, 'JAR-000301'),
        (14, 'Jar', 5, 3000, 'From Wallet EUR', NULL, NULL, 'JAR-000301'),
        (15, 'Wallet EUR', 4, -20000, 'Converted to BRL', NULL, NULL, 'BALANCE-000402'),
        (16, 'Wallet BRL', 4, 123640, 'Converted from EUR', NULL, NULL, 'BALANCE-000402'),
        (17, 'Wallet BRL', 3, -300000, 'To Caixa', 'Tess Transfer', caixa, NULL),
        (18, 'Main', 2, -100000, 'To Everyday', 'Tess Transfer', everyday, NULL),
        (19, 'Main', 7, -12000, 'Put aside', 'Tess Transfer', unknown, NULL),
        (20, 'Main', 3, -4000, 'Gift', NULL, NULL, NULL),
        (21, 'Main', 3, -4000, 'Wallet top-up', NULL, NULL, NULL),
        (22, 'Wallet EUR', 3, 4000, 'Money added', NULL, NULL, NULL)
    ) AS t (place, account, ago, amount, text, party, iban, reference)
    JOIN accounts a ON a.user_id = who AND a.name = t.account;

    -- As if the European Central Bank had published R$6.20 to the euro every day.
    INSERT INTO reference_rates (day, currency, per_euro_billionths)
    SELECT current_date - ago, 'BRL', 6200000000 FROM generate_series(0, 60) AS ago;
END;
$$;

-- Investments (docs/spec/08-investments.md), as if two Trading 212 accounts had
-- been synced for a year and their keys erased since: nothing reads them, so
-- what they show stays the same. Deposits pair with the bank's side by rules, and
-- the withdrawals by an answer in Review.
--
--   Trading 212 ISA   €4,000.00 a year ago and €150.00 a month put in, holdings,
--                     buys, sells and dividends, a value every week but three,
--                     and a cash that is €3.10 off. In the open month: €150.00
--                     put in, €230.00 taken out to Main and €60.00 to the Jar
--   Trading 212 old   doesn't count in the month: its €80.00 is in no figure
--
-- And €100.00 paid "Trading 212 card" 8 days ago: connecting the pretend
-- account `preview-invest-7Q2F` brings its deposit, and Review asks.
CREATE OR REPLACE FUNCTION pg_temp.fake_investments(who uuid) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    bank uuid;
    main uuid;
    jar uuid;
    isa uuid;
    old uuid;
    isa_key uuid;
    old_key uuid;
    item uuid := gen_random_uuid();
    -- The last reading, and the last whose cash matched.
    read_at CONSTANT timestamptz := date_trunc('day', now()) - interval '10 hours';
    matched_at CONSTANT timestamptz := date_trunc('day', now()) - interval '6 days';
BEGIN
    INSERT INTO connections (user_id, provider, institution, country, consent_expires_at,
                             created_at)
    VALUES (who, 'enablebanking', 'Banco Exemplo', 'PT', now() + interval '120 days',
            now() - interval '60 days')
    RETURNING id INTO bank;
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, history_start, created_at)
    VALUES (who, 'Main', 'checking', 'EUR', false, bank, 'preview-invest-main',
            current_date - 400, now())
    RETURNING id INTO main;
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, history_start, created_at)
    VALUES (who, 'Jar', 'savings', 'EUR', false, bank, 'preview-invest-jar',
            current_date - 400, now() + interval '1 second')
    RETURNING id INTO jar;
    INSERT INTO connections (user_id, provider, institution, environment, key_end, key_added_at,
                             status, created_at)
    VALUES (who, 'trading212', 'Trading 212', 'live', 'ISA1', now() - interval '360 days',
            'revoked', now() - interval '360 days')
    RETURNING id INTO isa_key;
    INSERT INTO connections (user_id, provider, institution, environment, key_end, key_added_at,
                             status, created_at)
    VALUES (who, 'trading212', 'Trading 212', 'live', 'OLD1', now() - interval '200 days',
            'revoked', now() - interval '200 days')
    RETURNING id INTO old_key;
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, history_start, created_at)
    VALUES (who, 'Trading 212 ISA', 'investment', 'EUR', false, isa_key, 'preview-isa-account',
            current_date - 360, now() + interval '2 seconds')
    RETURNING id INTO isa;
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, tracked, connection_id,
                          provider_account_id, history_start, created_at)
    VALUES (who, 'Trading 212 old', 'investment', 'EUR', false, false, old_key,
            'preview-old-account',
            current_date - 200, now() + interval '3 seconds')
    RETURNING id INTO old;

    INSERT INTO rules (user_id, position, account_id, description, action, to_account_id)
    VALUES
        (who, 1, main, 'Trading 212 ISA', 'transfer', isa),
        (who, 2, main, 'Trading 212 old', 'transfer', old);

    -- The bank's side.
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name, created_at)
    SELECT who, t.account, 'EUR', 'import', 'preview-invest-' || row_number() OVER (),
           current_date - t.ago, t.amount, t.text, t.text, now() - interval '1 day'
    FROM (
        SELECT main, l.ago + n * 30, l.amount, l.text
        FROM generate_series(0, 12) AS n, (VALUES
            (21, 245000, 'Northwind Ltd'),
            (17, -85000, 'Example Homes'),
            (12, -60000, 'Corner Market'),
            (6, -85000, 'Example Shop')
        ) AS l (ago, amount, text)
        UNION ALL SELECT main, 361, 400000, 'Example Savings'
        UNION ALL SELECT main, 360, -400000, 'Trading 212 ISA'
        UNION ALL SELECT main, 11 + n * 30, -15000, 'Trading 212 ISA'
                  FROM generate_series(0, 10) AS n
        UNION ALL VALUES
            (main, 9, -8000, 'Trading 212 old'),
            (main, 8, -10000, 'Trading 212 card'),
            (main, 4, 23000, 'From Trading 212'),
            (jar, 3, 6000, 'From Trading 212')
    ) AS t (account, ago, amount, text);

    -- Trading 212's side: what moved the cash.
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, raw, created_at)
    SELECT who, t.account, 'EUR', 'import', t.kind || ':preview-' || row_number() OVER (),
           current_date - t.ago, t.amount, t.text,
           jsonb_build_object(
               'history', CASE t.kind WHEN 'div' THEN 'dividends' ELSE 'transactions' END,
               'at', date_trunc('day', now()) - t.ago * interval '1 day' + interval '1 minute',
               'item', t.item),
           read_at
    FROM (
        SELECT isa, 'tx', 359, 400000, 'Deposit', '{"type": "DEPOSIT"}'::jsonb
        UNION ALL SELECT isa, 'tx', 10 + n * 30, 15000, 'Deposit', '{"type": "DEPOSIT"}'
                  FROM generate_series(0, 10) AS n
        UNION ALL SELECT isa, 'tx', 2 + n * 30, 38, 'Interest on cash',
                         '{"type": "INTEREST_ON_FREE_CASH"}'
                  FROM generate_series(0, 11) AS n
        UNION ALL SELECT isa, 'div', 9 + n * 91, 1640 + n * 35, 'Vanguard FTSE All-World · dividend',
                         '{"ticker": "VWRLa_EQ", "quantity": 30.5,
                           "instrument": {"name": "Vanguard FTSE All-World"}}'
                  FROM generate_series(0, 3) AS n
        UNION ALL SELECT isa, 'div', 13 + n * 30, 214, 'Realty Income · dividend',
                         '{"ticker": "O_US_EQ", "quantity": 12.4,
                           "instrument": {"name": "Realty Income"}}'
                  FROM generate_series(0, 6) AS n
        UNION ALL VALUES
            (isa, 'tx', 40, -70, 'Fee', '{"type": "FEE"}'::jsonb),
            (isa, 'tx', 5, -23000, 'Withdrawal', '{"type": "WITHDRAW"}'),
            (isa, 'tx', 4, -6000, 'Withdrawal', '{"type": "WITHDRAW"}'),
            (old, 'tx', 8, 8000, 'Deposit', '{"type": "DEPOSIT"}')
    ) AS t (account, kind, ago, amount, text, item);

    INSERT INTO transfers (user_id, debit_tx_id, credit_tx_id, source)
    SELECT who, o.id, i.id, 'user'
    FROM transactions o JOIN transactions i ON i.user_id = who AND i.amount_minor = -o.amount_minor
    WHERE o.user_id = who AND o.account_id = isa AND o.description = 'Withdrawal'
      AND i.description = 'From Trading 212';

    INSERT INTO investment_fills
        (user_id, account_id, provider_fill_id, provider_order_id, kind, ticker, isin, name, side,
         quantity, price, instrument_currency, net_value_minor, currency, fx_rate, taxes,
         filled_at, raw, created_at)
    SELECT who, isa, 'preview-fill-' || n, 'preview-order-' || n, 'TRADE', f.ticker, f.isin,
           f.name, f.side, f.quantity, f.price, f.money, f.net, 'EUR', 1, f.taxes::jsonb,
           date_trunc('day', now()) - f.ago * interval '1 day' + interval '2 minutes', '{}', read_at
    FROM (
        SELECT 1, 358, 'VWRLa_EQ', 'IE00B3RBWM25', 'Vanguard FTSE All-World', 'buy', 20.5, 124.1,
               'EUR', -254405, '[]'
        UNION ALL SELECT 2 + n, 310 - n * 30, 'VWRLa_EQ', 'IE00B3RBWM25',
                         'Vanguard FTSE All-World', 'buy', 1, 126 + n, 'EUR',
                         -(12600 + n * 100), '[]'
                  FROM generate_series(0, 9) AS n
        UNION ALL VALUES
            (20, 340, 'AAPL_US_EQ', 'US0378331005', 'Apple', 'buy', 4, 205.4, 'USD', -75640,
             '[{"name": "CURRENCY_CONVERSION_FEE", "quantity": -1.13, "currency": "EUR"}]'),
            (21, 330, 'O_US_EQ', 'US7561091049', 'Realty Income', 'buy', 12.4, 55.1, 'USD',
             -63120, '[{"name": "CURRENCY_CONVERSION_FEE", "quantity": -0.94, "currency": "EUR"}]'),
            (22, 5, 'AAPL_US_EQ', 'US0378331005', 'Apple', 'sell', 1.5, 228.8, 'USD', 31480,
             '[{"name": "CURRENCY_CONVERSION_FEE", "quantity": -0.47, "currency": "EUR"}]')
    ) AS f (n, ago, ticker, isin, name, side, quantity, price, money, net, taxes);

    -- A value a week, as it grew with what was put in, but for three weeks in
    -- which nothing was read.
    INSERT INTO balance_snapshots
        (user_id, account_id, source, balance_type, amount_minor, currency, reference_date,
         created_at)
    SELECT who, isa, 'import', 'total',
           400000 + (359 - ago) / 30 * 15000 + (359 - ago) * 185
               + (6000 * sin(ago / 23.0))::bigint,
           'EUR', current_date - ago, date_trunc('day', now()) - ago * interval '1 day'
    FROM generate_series(8, 358, 7) AS ago
    WHERE ago NOT BETWEEN 180 AND 200;

    -- The last reading, with what it holds.
    INSERT INTO position_snapshots
        (user_id, account_id, ticker, isin, name, quantity, price, instrument_currency,
         value_minor, cost_minor, currency, fetched_at)
    VALUES
        (who, isa, 'VWRLa_EQ', 'IE00B3RBWM25', 'Vanguard FTSE All-World', 30.5, 141.504, 'EUR',
         431587, 384905, 'EUR', read_at),
        (who, isa, 'O_US_EQ', 'US7561091049', 'Realty Income', 12.4, 56.03, 'USD',
         65620, 63120, 'EUR', read_at),
        (who, isa, 'AAPL_US_EQ', 'US0378331005', 'Apple', 2.5, 228.8, 'USD',
         54028, 47275, 'EUR', read_at);
    -- The cash matched six days ago. What moved since adds up to €3.10 more than
    -- what Trading 212 says.
    INSERT INTO balance_snapshots
        (user_id, account_id, source, balance_type, amount_minor, currency, reference_date,
         created_at, off_minor, checked_at)
    SELECT who, isa, 'import', b.kind, b.amount, 'EUR', b.at::date, b.at, b.off,
           CASE WHEN b.off IS NOT NULL THEN read_at END
    FROM (VALUES
        ('cash', matched_at, 49951::bigint, 0::bigint),
        ('cash', read_at, 52159, -310),
        ('investments', read_at, 551235, NULL),
        ('total', read_at, 603394, NULL)
    ) AS b (kind, at, amount, off);
    INSERT INTO balance_snapshots
        (user_id, account_id, source, balance_type, amount_minor, currency, reference_date,
         created_at)
    SELECT who, old, 'import', kind, amount, 'EUR', read_at::date, read_at
    FROM (VALUES ('cash', 8000::bigint), ('investments', 0), ('total', 8000)) AS b (kind, amount);

    -- The plan has the deposit as a saving.
    INSERT INTO plan_items (id, user_id, type) VALUES (item, who, 'saving');
    INSERT INTO plan_item_versions
        (plan_item_id, user_id, applies_from, name, amount_minor, due_day)
    VALUES (item, who, current_date - 21, 'Invest', 15000, extract(day FROM current_date - 11));
    INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
    SELECT id, who, item, 'rule' FROM transactions
    WHERE user_id = who AND account_id = main AND description = 'Trading 212 ISA'
      AND booked_on = current_date - 11;
END;
$$;

-- Alex's categories, which Olive and Leo have too. Groceries and Eating out are
-- linked to their envelopes only through their category, which leaves the month
-- as it is; the other items say what they cover too. Rahvo's list, with four of Alex's own:
--
--   Gym      inside Health, in use
--   Pets     never used, so it can be deleted
--   Hobbies  archived, still on last month's concert
--   Snacks   merged into Eating out
--
-- The cash withdrawal had one before it was called a transfer. Alex hid Education.
--
-- What Alex didn't choose, the server works out within half a minute of loading
-- this file:
--
--   City Transport   by the first rule, in every month
--   Birthday gift    by a rule
--   Example Mobile   this month's: suggested by its IBAN, sure enough to count
--   Pharmacy         this month's: suggested by last month's, so Review asks
--   Weekend trip     five in closed months, one group in Review
--   Bookshop, Parking  nothing to go by: Review asks
--
-- Two of the rules set nothing: "city" fits what the one above it decides, and
-- nothing was ever paid to Example Cinema. The one about the concert sets an
-- archived category.
CREATE OR REPLACE FUNCTION pg_temp.fake_categories(who uuid, start date) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    gym uuid;
    hobbies uuid;
    snacks uuid;
BEGIN
    INSERT INTO categories (user_id, name, kind, parent_key, mark)
    VALUES (who, 'Gym', 'expense', 'health', 'circle') RETURNING id INTO gym;
    INSERT INTO categories (user_id, name, kind, mark)
    VALUES (who, 'Pets', 'expense', 'half');
    INSERT INTO categories (user_id, name, kind, mark, archived_at)
    VALUES (who, 'Hobbies', 'expense', 'quarter', now()) RETURNING id INTO hobbies;
    INSERT INTO categories (user_id, name, kind, mark, archived_at, merged_into_key)
    VALUES (who, 'Snacks', 'expense', 'triangle', now(), 'eating_out') RETURNING id INTO snacks;
    INSERT INTO hidden_categories (user_id, category_key) VALUES (who, 'education');

    INSERT INTO transaction_categories
        (transaction_id, user_id, category_id, category_key, source)
    SELECT t.id, who, given.id, given.key, 'user'
    FROM (VALUES
        ('Northwind Ltd', NULL::uuid, 'salary'),
        ('Marketplace sale', NULL, 'sales'),
        ('Example Homes', NULL, 'rent'),
        ('City Utilities', NULL, 'utilities'),
        ('Example Mobile', NULL, 'phone_internet'),
        ('Example Gym', gym, NULL),
        ('Example Video', NULL, 'subscriptions'),
        ('Example Insurance', NULL, 'insurance'),
        ('Corner Market', NULL, 'groceries'),
        ('Blue Cafe', NULL, 'eating_out'),
        ('Example Shop', NULL, 'shopping'),
        ('Pharmacy', NULL, 'health'),
        ('Dentist', NULL, 'health'),
        ('Train tickets', NULL, 'travel'),
        ('Shoes', NULL, 'clothes'),
        ('Cash withdrawal', NULL, 'shopping')
    ) AS given (party, id, key)
    JOIN transactions t ON t.user_id = who AND t.counterparty_name = given.party
    WHERE NOT (given.party IN ('Example Mobile', 'Pharmacy') AND t.booked_on >= start);
    INSERT INTO category_rules (user_id, position, payee, description, category_id, category_key)
    VALUES
        (who, 1, 'City Transport', NULL, NULL, 'public_transport'),
        (who, 2, NULL, 'city', NULL, 'utilities'),
        (who, 3, 'Birthday gift', NULL, NULL, 'gifts'),
        (who, 4, 'Concert', NULL, hobbies, NULL),
        (who, 5, 'Example Cinema', NULL, NULL, 'leisure');
    -- One of them was a snack.
    UPDATE transaction_categories SET category_id = snacks, category_key = NULL
    WHERE transaction_id = (SELECT id FROM transactions
                            WHERE user_id = who AND counterparty_name = 'Blue Cafe'
                            ORDER BY booked_on, id LIMIT 1);

    INSERT INTO plan_item_categories
        (plan_item_id, applies_from, user_id, category_key)
    SELECT v.plan_item_id, v.applies_from, who, covers.key
    FROM (VALUES
        ('Rent', 'rent'), ('Electricity and water', 'utilities'), ('Phone', 'phone_internet'),
        ('Streaming', 'subscriptions'), ('Home insurance', 'insurance'),
        ('Groceries', 'groceries'), ('Eating out', 'eating_out'), ('Transport', 'transport'),
        ('Personal', 'shopping')
    ) AS covers (item, key)
    JOIN plan_item_versions v ON v.user_id = who AND v.name = covers.item;
    DELETE FROM transaction_plan_items l
    USING plan_item_versions v
    WHERE l.user_id = who AND v.plan_item_id = l.plan_item_id AND v.user_id = who
      AND v.name IN ('Groceries', 'Eating out');
END;
$$;

-- A credit card whose last statement closed `closed` days ago and is due `due`
-- days after today (before it when below zero). Kept by hand, or shared by the
-- bank of the user's main account, which usually pays it.
CREATE OR REPLACE FUNCTION pg_temp.fake_card(
    who uuid, called text, hand boolean, closed integer, due integer, card_limit bigint
) RETURNS void LANGUAGE sql AS $$
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, history_start, credit_limit_minor, bank_limit_minor,
                          closing_day, due_day, pays_from, card_end, synced_at, created_at)
    SELECT who, called, 'credit_card', 'EUR', hand,
           CASE WHEN NOT hand THEN main.connection_id END,
           CASE WHEN NOT hand THEN 'preview-card-' || called || who END,
           CASE WHEN NOT hand THEN current_date - 90 END,
           CASE WHEN hand THEN card_limit END, CASE WHEN NOT hand THEN card_limit END,
           extract(day FROM current_date - closed)::integer,
           extract(day FROM current_date + due)::integer, main.id,
           CASE WHEN NOT hand THEN '4021' END, main.synced_at, clock_timestamp()
    FROM accounts main WHERE main.user_id = who AND main.name = 'Main account';
$$;

-- A purchase (or money in) on a card, `ago` days ago, booked `later` days after.
CREATE OR REPLACE FUNCTION pg_temp.fake_on_card(
    who uuid, called text, ago integer, amount bigint, payer text, item text DEFAULT NULL,
    what text DEFAULT NULL, later integer DEFAULT 0
) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    tx uuid := gen_random_uuid();
BEGIN
    INSERT INTO transactions
        (id, user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, raw)
    SELECT tx, who, a.id, a.currency, CASE WHEN a.by_hand THEN 'manual' ELSE 'import' END,
           CASE WHEN NOT a.by_hand THEN tx::text END, current_date - ago + later, amount, payer,
           CASE WHEN NOT a.by_hand THEN jsonb_build_object('transaction',
               jsonb_build_object('transaction_date', (current_date - ago)::text)) END
    FROM accounts a WHERE a.user_id = who AND a.name = called;
    IF what IS NOT NULL THEN
        INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
        VALUES (tx, who, what, 'user');
    END IF;
    IF item IS NOT NULL THEN
        INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
        SELECT tx, who, v.plan_item_id, 'rule'
        FROM plan_item_versions v WHERE v.user_id = who AND v.name = item;
    END IF;
END;
$$;

-- What was owed on a card before its first transaction here: nothing.
CREATE OR REPLACE FUNCTION pg_temp.fake_owed(who uuid, called text) RETURNS void
LANGUAGE sql AS $$
    INSERT INTO balance_snapshots
        (user_id, account_id, source, amount_minor, currency, reference_date, balance_type)
    SELECT who, a.id, CASE WHEN a.by_hand THEN 'manual' ELSE 'import' END, 0, 'EUR',
           current_date - 90, CASE WHEN NOT a.by_hand THEN 'CLBD' END
    FROM accounts a WHERE a.user_id = who AND a.name = called;
$$;

-- The three users with credit cards (docs/design/cards). All have the month under
-- way, paid from the main account, and buy some things on a card.
CREATE OR REPLACE FUNCTION pg_temp.fake_cards(carla uuid, rita uuid, oscar uuid) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE
    who uuid;
    start CONSTANT date := current_date - 21;
BEGIN
    FOREACH who IN ARRAY ARRAY[carla, rita, oscar] LOOP
        PERFORM pg_temp.fake_history(who, start, start, 2);
        -- What was bought on the card last month stays there.
        INSERT INTO period_carries (user_id, day, carry) VALUES (who, start - 7, 'nothing');
        PERFORM pg_temp.fake_main_income(who, start);
        PERFORM pg_temp.fake_bills(who, start);
        PERFORM pg_temp.fake_spending(who, start + 1, 14000, 6, 'Groceries', 'Corner Market');
    END LOOP;

    -- Carla: closed 6 days ago at €114.35, and the bank says €126.75. It closed a
    -- day later than usual: moving the date takes the bakery in, and they agree.
    PERFORM pg_temp.fake_card(carla, 'Gold card', false, 6, 9, 200000);
    PERFORM pg_temp.fake_owed(carla, 'Gold card');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 50, -24210, 'Winter coat');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 44, -14000, 'Theatre tickets');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 27, 38210, 'Payment received', NULL,
                                 'transfer');
    PERFORM pg_temp.fake_tx(carla, current_date - 27, -38210, 'Card payment', NULL, 'transfer');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 20, -3685, 'Corner Market', 'Groceries');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 17, 1500, 'Shoe shop, refund');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 12, -3850, 'Blue Cafe', 'Eating out');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 11, -750, 'Taxi', 'Transport');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 9, -2450, 'Cinema');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 6, -2200, 'Florist', NULL, NULL, 2);
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 5, -1240, 'Bakery', 'Groceries');
    PERFORM pg_temp.fake_on_card(carla, 'Gold card', 2, -4410, 'Corner Market', 'Groceries');
    INSERT INTO balance_snapshots
        (user_id, account_id, source, amount_minor, currency, reference_date, balance_type, anchor)
    SELECT carla, id, 'import', -12675, 'EUR', current_date - 5, 'PRCD', false
    FROM accounts WHERE user_id = carla AND name = 'Gold card';
    -- And one kept by hand, with nothing but its open statement.
    PERFORM pg_temp.fake_card(carla, 'Store card', true, 20, -10, NULL);
    PERFORM pg_temp.fake_owed(carla, 'Store card');
    PERFORM pg_temp.fake_on_card(carla, 'Store card', 3, -6400, 'Bed linen');

    -- Rita: €400.00 closed 20 days ago, €250.00 of it paid, due 6 days ago.
    PERFORM pg_temp.fake_card(rita, 'Gold card', false, 20, -6, 150000);
    PERFORM pg_temp.fake_owed(rita, 'Gold card');
    PERFORM pg_temp.fake_on_card(rita, 'Gold card', 40, -31000, 'Washing machine repair');
    PERFORM pg_temp.fake_on_card(rita, 'Gold card', 30, -9000, 'Winter boots');
    PERFORM pg_temp.fake_on_card(rita, 'Gold card', 8, 25000, 'Payment received', NULL,
                                 'transfer');
    PERFORM pg_temp.fake_tx(rita, current_date - 8, -25000, 'Card payment', NULL, 'transfer');
    PERFORM pg_temp.fake_on_card(rita, 'Gold card', 4, -310, 'Interest');
    PERFORM pg_temp.fake_on_card(rita, 'Gold card', 3, -2790, 'Blue Cafe', 'Eating out');

    -- Oscar: €412.00 due 5 days ago, whose payment reached the card and was taken
    -- for a refund; and €75.00 due 4 days ago on a card kept by hand.
    PERFORM pg_temp.fake_card(oscar, 'Gold card', false, 18, -5, 100000);
    PERFORM pg_temp.fake_owed(oscar, 'Gold card');
    PERFORM pg_temp.fake_on_card(oscar, 'Gold card', 35, -41200, 'Bicycle');
    PERFORM pg_temp.fake_on_card(oscar, 'Gold card', 7, 41200, 'Payment received');
    PERFORM pg_temp.fake_tx(oscar, current_date - 8, -41200, 'Card payment', NULL, 'transfer');
    PERFORM pg_temp.fake_card(oscar, 'Store card', true, 16, -4, 50000);
    PERFORM pg_temp.fake_owed(oscar, 'Store card');
    PERFORM pg_temp.fake_on_card(oscar, 'Store card', 24, -7500, 'Desk lamp');
END;
$$;

-- Ines pays purchases in instalments (docs/design/cards), on a card that closed 6
-- days ago; Nadia pays a card that is not here. Both have the month under way.
CREATE OR REPLACE FUNCTION pg_temp.fake_instalments(ines uuid, nadia uuid) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE
    who uuid;
    start CONSTANT date := current_date - 21;
    closed CONSTANT date := current_date - 6;
    -- The two statements before it closed then.
    before CONSTANT date := (closed - interval '1 month')::date;
    first CONSTANT date := (closed - interval '2 months')::date;
BEGIN
    FOREACH who IN ARRAY ARRAY[ines, nadia] LOOP
        PERFORM pg_temp.fake_history(who, start, start, 2);
        INSERT INTO period_carries (user_id, day, carry) VALUES (who, start - 7, 'nothing');
        PERFORM pg_temp.fake_main_income(who, start);
        PERFORM pg_temp.fake_bills(who, start);
        PERFORM pg_temp.fake_spending(who, start + 1, 14000, 6, 'Groceries', 'Corner Market');
    END LOOP;

    PERFORM pg_temp.fake_card(ines, 'Gold card', false, 6, 9, 200000);
    PERFORM pg_temp.fake_owed(ines, 'Gold card');
    -- Booked whole and split in 6 by Ines: three billed, three to come.
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - first + 10, -60000, 'Laptop');
    INSERT INTO instalment_plans
        (user_id, transaction_id, count, total_minor, first_month, created_at)
    SELECT ines, id, 6, 60000, date_trunc('month', first)::date, first - 9
    FROM transactions WHERE user_id = ines AND description = 'Laptop';
    -- A line for each instalment: Ines said yes to these...
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - before + 3, -4000,
                                 'ONLINE COURSE 01/04');
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - closed + 3, -4000,
                                 'ONLINE COURSE 02/04');
    INSERT INTO instalment_plans (user_id, transaction_id, created_at)
    SELECT ines, id, before
    FROM transactions WHERE user_id = ines AND description = 'ONLINE COURSE 01/04';
    -- ...and Review asks about these.
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - before + 2, -3000,
                                 'DISHWASHER 01/05');
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - closed + 2, -3000,
                                 'DISHWASHER 02/05');
    -- Booked whole on the open statement: one to split.
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', 3, -24000, 'Mattress');
    -- Both sides of the payment of each statement, as the bank brings them.
    PERFORM pg_temp.fake_tx(ines, first + 19, -10000, 'LIQUIDACAO CARTAO CREDITO');
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - first - 20, 10000,
                                 'Payment received');
    PERFORM pg_temp.fake_tx(ines, before + 19, -17000, 'LIQUIDACAO CARTAO CREDITO');
    PERFORM pg_temp.fake_on_card(ines, 'Gold card', current_date - before - 20, 17000,
                                 'Payment received');

    -- The bank has only what it billed in this one's balance, and a wrong limit:
    -- "you owe 0.00, limit 20.00", with three of four instalments still to pay.
    PERFORM pg_temp.fake_card(ines, 'Blue card', false, 6, 9, 2000);
    PERFORM pg_temp.fake_on_card(ines, 'Blue card', current_date - closed + 12, -48000, 'Sofa');
    INSERT INTO instalment_plans
        (user_id, transaction_id, count, total_minor, first_month, created_at)
    SELECT ines, id, 4, 48000, date_trunc('month', closed)::date, closed - 11
    FROM transactions WHERE user_id = ines AND description = 'Sofa';
    PERFORM pg_temp.fake_tx(ines, current_date - 3, -12000, 'LIQUIDACAO CARTAO CREDITO');
    PERFORM pg_temp.fake_on_card(ines, 'Blue card', 2, 12000, 'Payment received');
    INSERT INTO balance_snapshots
        (user_id, account_id, source, amount_minor, currency, reference_date, balance_type)
    SELECT ines, id, 'import', 0, 'EUR', current_date, 'CLBD'
    FROM accounts WHERE user_id = ines AND name = 'Blue card';

    -- A card kept by hand has no other side: Review asks if this paid it.
    PERFORM pg_temp.fake_card(ines, 'Store card', true, 20, 4, NULL);
    PERFORM pg_temp.fake_owed(ines, 'Store card');
    PERFORM pg_temp.fake_on_card(ines, 'Store card', 40, -5500, 'Garden chairs');
    PERFORM pg_temp.fake_tx(ines, current_date - 5, -5500, 'PAG CARTAO LOJA');

    -- With no card account, all Rahvo sees is this expense, and it asks nothing.
    PERFORM pg_temp.fake_tx(nadia, current_date - 5, -21000, 'PAG CARTAO CREDITO');
END;
$$;

-- Iris split three purchases in 3 at 9.9% a year and 4% of tax on the interest
-- (issue #109), on a card that closed 6 days ago and is paid in full. The bank
-- wrote its interest and its taxes as lines of their own.
CREATE OR REPLACE FUNCTION pg_temp.fake_interest(iris uuid) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE
    start CONSTANT date := current_date - 21;
    closed CONSTANT date := current_date - 6;
BEGIN
    PERFORM pg_temp.fake_history(iris, start, start, 2);
    INSERT INTO period_carries (user_id, day, carry) VALUES (iris, start - 7, 'nothing');
    PERFORM pg_temp.fake_main_income(iris, start);
    PERFORM pg_temp.fake_bills(iris, start);
    PERFORM pg_temp.fake_spending(iris, start + 1, 14000, 6, 'Groceries', 'Corner Market');

    PERFORM pg_temp.fake_card(iris, 'Gold card', false, 6, 9, 200000);
    PERFORM pg_temp.fake_owed(iris, 'Gold card');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 19, -48000, 'Sofa');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 18, -45000, 'Desk');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 17, -30000, 'Lamp');
    INSERT INTO instalment_plans
        (user_id, transaction_id, count, total_minor, first_month, rate_millipct, tax_millipct,
         created_at)
    SELECT iris, id, 3, -amount_minor, date_trunc('month', closed)::date, 9900, 4000, closed - 9
    FROM transactions WHERE user_id = iris AND description IN ('Sofa', 'Desk', 'Lamp');
    -- The tax on splitting each one, charged once.
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 15, -68, 'IMP DO SELO S/PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 15, -63, 'IMP DO SELO S/PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 15, -42, 'IMP DO SELO S/PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 12, -2000, 'Bakery', 'Groceries');
    -- The interest of the first month and the tax on it. The sofa's is a cent more
    -- than what Rahvo works out.
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -397, 'JUROS PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -371, 'JUROS PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -248, 'JUROS PAG FRAC');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -16, 'IMP DO SELO S/JUROS');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -15, 'IMP DO SELO S/JUROS');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 6, -10, 'IMP DO SELO S/JUROS');
    -- What the bank asked for: 162.75 + 152.58 + 101.72, the taxes and the bakery.
    PERFORM pg_temp.fake_tx(iris, current_date - 3, -43878, 'LIQUIDACAO CARTAO CREDITO');
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 2, 43878, 'Payment received');
    -- On the open statement: the example of the issue, to split.
    PERFORM pg_temp.fake_on_card(iris, 'Gold card', 1, -73000, 'Television');
END;
$$;

DO $$
DECLARE
    alex CONSTANT uuid := '00000000-0000-4000-8000-000000000001';
    olive CONSTANT uuid := '00000000-0000-4000-8000-000000000002';
    leo CONSTANT uuid := '00000000-0000-4000-8000-000000000003';
    cora CONSTANT uuid := '00000000-0000-4000-8000-000000000004';
    cleo CONSTANT uuid := '00000000-0000-4000-8000-000000000005';
    tess CONSTANT uuid := '00000000-0000-4000-8000-000000000007';
    ivy CONSTANT uuid := '00000000-0000-4000-8000-000000000011';
    hugo CONSTANT uuid := '00000000-0000-4000-8000-000000000019';
    rita CONSTANT uuid := '00000000-0000-4000-8000-000000000020';
    sofia CONSTANT uuid := '00000000-0000-4000-8000-000000000021';
    start date;
    payday date;
BEGIN
    start := current_date - 21;
    PERFORM pg_temp.fake_history(alex, start, start, 6);
    PERFORM pg_temp.fake_main_income(alex, start);
    PERFORM pg_temp.fake_bills(alex, start);
    PERFORM pg_temp.fake_extras(alex, start);
    PERFORM pg_temp.fake_spending(alex, start + 1, 26830, 11, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_spending(alex, start + 6, 2200, 3, 'Transport', 'City Transport');
    PERFORM pg_temp.fake_spending(alex, start + 9, 3500, 2, 'Personal', 'Example Shop');
    PERFORM pg_temp.fake_cash(alex);
    PERFORM pg_temp.fake_categories(alex, start);

    start := current_date - 25;
    PERFORM pg_temp.fake_history(olive, start, start, 6);
    PERFORM pg_temp.fake_main_income(olive, start);
    PERFORM pg_temp.fake_bills(olive, start);
    PERFORM pg_temp.fake_extras(olive, start);
    PERFORM pg_temp.fake_spending(olive, start + 1, 44620, 17, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_spending(olive, start + 6, 3800, 4, 'Transport', 'City Transport');
    PERFORM pg_temp.fake_spending(olive, start + 9, 6200, 4, 'Personal', 'Example Shop');
    PERFORM pg_temp.fake_tx(olive, start + 22, -18000, 'Garage');
    PERFORM pg_temp.fake_categories(olive, start);

    -- Long enough for any month's next payday to be late. The missing bill has no
    -- due day in the plan.
    start := current_date - 40;
    PERFORM pg_temp.fake_history(leo, start, start, 6, 'Home insurance');
    PERFORM pg_temp.fake_main_income(leo, start);
    PERFORM pg_temp.fake_bills(leo, start, 'Home insurance');
    PERFORM pg_temp.fake_extras(leo, start);
    PERFORM pg_temp.fake_spending(leo, start + 1, 39810, 16, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_spending(leo, start + 6, 4100, 4, 'Transport', 'City Transport');
    PERFORM pg_temp.fake_spending(leo, start + 9, 7400, 3, 'Personal', 'Example Shop');
    PERFORM pg_temp.fake_tx(leo, start + 32, -3100, 'Taxi');
    PERFORM pg_temp.fake_categories(leo, start);

    -- No confirmed salary, so its months are the calendar's.
    start := date_trunc('month', current_date)::date;
    payday := least(start + 1, current_date);
    PERFORM pg_temp.fake_history(cora, start, payday, 2);
    PERFORM pg_temp.fake_bills(cora, start);
    PERFORM pg_temp.fake_extras(cora, start);
    PERFORM pg_temp.fake_spending(cora, start + 1, 26830, 11, 'Groceries', 'Corner Market');

    start := current_date;
    PERFORM pg_temp.fake_history(cleo, start, start, 6);
    PERFORM pg_temp.fake_main_income(cleo, start);
    -- Her shoes of every month are nothing to plan: Review has no question.
    INSERT INTO declined_recurring (user_id, payer_key) VALUES (cleo, 'shoes');

    -- Six closed months, and a plan only from the last two on. The rent is known
    -- by its category alone.
    start := current_date - 21;
    PERFORM pg_temp.fake_history(hugo, start, start, 6);
    UPDATE plan_item_versions SET applies_from = (start - interval '2 months')::date
    WHERE user_id = hugo;
    PERFORM pg_temp.fake_main_income(hugo, start);
    PERFORM pg_temp.fake_bills(hugo, start);
    PERFORM pg_temp.fake_extras(hugo, start);
    PERFORM pg_temp.fake_spending(hugo, start + 1, 26830, 11, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_categories(hugo, start);
    DELETE FROM transaction_plan_items l
    USING plan_item_versions v
    WHERE l.user_id = hugo AND v.user_id = hugo AND v.plan_item_id = l.plan_item_id
      AND v.name = 'Rent';

    start := current_date - 21;
    PERFORM pg_temp.fake_history(rita, start, start, 11);
    PERFORM pg_temp.fake_main_income(rita, start);
    PERFORM pg_temp.fake_bills(rita, start);
    PERFORM pg_temp.fake_spending(rita, start + 1, 26830, 11, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_recurring(rita, start);

    PERFORM pg_temp.fake_history(sofia, start, start, 2);
    PERFORM pg_temp.fake_main_income(sofia, start);
    PERFORM pg_temp.fake_bills(sofia, start);
    PERFORM pg_temp.fake_spending(sofia, start + 1, 26830, 11, 'Groceries', 'Corner Market');
    PERFORM pg_temp.fake_repeating(sofia, start);

    PERFORM pg_temp.fake_transfers(tess);
    -- Spent in reais: no total in euros has it.
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name)
    SELECT tess, id, currency, 'import', 'preview-reais', current_date - 1, -8500,
           'Bakery', 'Example Bakery'
    FROM accounts WHERE user_id = tess AND name = 'Wallet BRL';
    PERFORM pg_temp.fake_main_income(tess, current_date - 21);

    PERFORM pg_temp.fake_savings('00000000-0000-4000-8000-000000000015');
    PERFORM pg_temp.fake_main_income('00000000-0000-4000-8000-000000000015', current_date - 21);
    PERFORM pg_temp.fake_broker('00000000-0000-4000-8000-000000000018');

    PERFORM pg_temp.fake_cards(
        '00000000-0000-4000-8000-000000000008', '00000000-0000-4000-8000-000000000009',
        '00000000-0000-4000-8000-000000000010');
    PERFORM pg_temp.fake_instalments(
        '00000000-0000-4000-8000-000000000012', '00000000-0000-4000-8000-000000000013');
    PERFORM pg_temp.fake_interest('00000000-0000-4000-8000-000000000016');
    PERFORM pg_temp.fake_unnamed_salary('00000000-0000-4000-8000-000000000017');
    PERFORM pg_temp.fake_investments(ivy);
    PERFORM pg_temp.fake_main_income(ivy, current_date - 21);

    -- The connections' states, once every transaction is written.
    UPDATE connections SET consent_expires_at = now() + interval '9 days'
    WHERE user_id = olive;
    UPDATE connections SET consent_expires_at = now() - interval '5 days'
    WHERE user_id = leo;
    UPDATE accounts SET synced_at = now() - interval '5 days' WHERE user_id = leo;

    -- Cora renewed an access that had lapsed: some days are missing, into this
    -- month, and one account was left out.
    INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                          provider_account_id, synced_at, shared)
    SELECT cora, a.name, 'savings', 'EUR', false, c.id, a.provider_account_id, a.synced_at,
           a.shared
    FROM connections c,
         (VALUES ('Savings account', 'preview-cora-savings', now(), true),
                 ('Old savings', 'preview-cora-old', now() - interval '120 days', false)
         ) AS a (name, provider_account_id, synced_at, shared)
    WHERE c.user_id = cora;
    start := date_trunc('month', current_date)::date;
    INSERT INTO account_gaps (user_id, account_id, from_on, to_on, reason)
    SELECT cora, id, start - 12, start, 'consent_lapsed'
    FROM accounts WHERE user_id = cora AND name = 'Savings account';
END;
$$;

COMMIT;
