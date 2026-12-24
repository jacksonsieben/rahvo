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
    ('00000000-0000-4000-8000-000000000007', 'Tess Transfer', 'transfers@example.com')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;

INSERT INTO identities (user_id, provider, subject, secret_hash)
SELECT u.id, 'password', u.id::text, alex.secret_hash
FROM users u, identities alex
WHERE u.id BETWEEN '00000000-0000-4000-8000-000000000002'
               AND '00000000-0000-4000-8000-000000000007'
  AND alex.provider = 'password'
  AND alex.subject = '00000000-0000-4000-8000-000000000001'
ON CONFLICT (provider, subject) DO UPDATE SET secret_hash = EXCLUDED.secret_hash;

BEGIN;

TRUNCATE categories, hidden_categories, connections, connection_starts, accounts, plan_items, income_sources, declined_payers,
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
    FROM accounts a WHERE a.user_id = who AND NOT a.by_hand;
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

DO $$
DECLARE
    alex CONSTANT uuid := '00000000-0000-4000-8000-000000000001';
    olive CONSTANT uuid := '00000000-0000-4000-8000-000000000002';
    leo CONSTANT uuid := '00000000-0000-4000-8000-000000000003';
    cora CONSTANT uuid := '00000000-0000-4000-8000-000000000004';
    cleo CONSTANT uuid := '00000000-0000-4000-8000-000000000005';
    tess CONSTANT uuid := '00000000-0000-4000-8000-000000000007';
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

    PERFORM pg_temp.fake_transfers(tess);
    -- Spent in reais: no total in euros has it.
    INSERT INTO transactions
        (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
         description, counterparty_name)
    SELECT tess, id, currency, 'import', 'preview-reais', current_date - 1, -8500,
           'Bakery', 'Example Bakery'
    FROM accounts WHERE user_id = tess AND name = 'Wallet BRL';
    PERFORM pg_temp.fake_main_income(tess, current_date - 21);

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
