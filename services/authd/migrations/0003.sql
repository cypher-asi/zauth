ALTER TABLE accounts ADD COLUMN custody_generation bigint NOT NULL DEFAULT 1;
CREATE TABLE deletion_receipts(token_hash bytea PRIMARY KEY,expires_at timestamptz NOT NULL);
ALTER TABLE legacy_bindings ADD COLUMN evidence_ref text;
ALTER TABLE connected_identifiers ADD COLUMN source text NOT NULL DEFAULT 'user';
