CREATE TABLE vault_entries (
    account_id UUID PRIMARY KEY,
    root_key BYTEA NOT NULL UNIQUE,
    recovery_key BYTEA NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('encrypted_backup','managed_recovery')),
    payload BYTEA NOT NULL,
    wrap_nonce BYTEA,
    CHECK ((mode='encrypted_backup' AND wrap_nonce IS NULL) OR (mode='managed_recovery' AND wrap_nonce IS NOT NULL AND octet_length(wrap_nonce)=24)),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
