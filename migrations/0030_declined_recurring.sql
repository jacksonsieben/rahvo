-- "Not a plan item", of payments that repeat (spec 03, "The review queue"): whom
-- they are to, as `rahvo_domain::month::salary::Payer::key` has it. It is not
-- suggested again.
CREATE TABLE declined_recurring (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    payer_key text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, payer_key)
);
