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
