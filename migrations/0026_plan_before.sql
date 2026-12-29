-- A plan item can also hold in the closed months from before the user had a plan
-- (imported history). Those versions are marked, so that the months that really
-- had a plan stay known, and are never rewritten.
ALTER TABLE plan_item_versions ADD COLUMN before_plan boolean NOT NULL DEFAULT false;
