-- Fake data for the preview image (Dockerfile target `preview`), loaded after
-- the API has applied the migrations. Everything here is invented; it must run
-- again without harm (a restart loads it again).
--
-- It grows with the schema: each feature that adds tables adds its fake rows
-- here, and the import adds a fake Enable Banking once it exists.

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
