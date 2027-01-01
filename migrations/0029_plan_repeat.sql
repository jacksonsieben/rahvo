-- Plan items that don't come every month (spec 01, "Items that don't come every
-- month"). What is here already comes every month, and stays as it is.
ALTER TABLE plan_item_versions
    ADD COLUMN repeat text NOT NULL DEFAULT 'monthly'
        CHECK (repeat IN ('monthly', 'every_months', 'every_weeks', 'about_weeks', 'once')),
    -- So many months or weeks; of 'about_weeks', the fewest.
    ADD COLUMN repeat_every integer CHECK (repeat_every BETWEEN 1 AND 120),
    -- Of 'about_weeks', the most.
    ADD COLUMN repeat_to integer CHECK (repeat_to BETWEEN 1 AND 120),
    -- The next time it comes; of 'about_weeks', the last time it came.
    ADD COLUMN repeat_on date,
    -- A part is put aside every month, instead of all of it in the month it comes.
    ADD COLUMN spread boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT plan_item_versions_repeat CHECK (
        (repeat_on IS NULL) = (repeat = 'monthly')
        AND (repeat_every IS NULL) = (repeat IN ('monthly', 'once'))
        AND (repeat_to IS NULL) = (repeat <> 'about_weeks')
        AND (repeat <> 'about_weeks' OR repeat_every < repeat_to)
        AND NOT (spread AND repeat IN ('monthly', 'once'))
    );
