ALTER TABLE vault_entries ADD COLUMN generation bigint NOT NULL DEFAULT 1, ADD COLUMN wrapping_key_id bytea;
CREATE TABLE vault_withdrawals(account_hash bytea PRIMARY KEY, revoked_through bigint NOT NULL);
CREATE TABLE vault_events (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, account_hash bytea NOT NULL,
    operation text NOT NULL, happened_at timestamptz NOT NULL DEFAULT now());
