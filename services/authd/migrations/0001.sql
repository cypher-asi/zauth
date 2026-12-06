CREATE TABLE accounts (
    id UUID PRIMARY KEY,
    identity_id UUID NOT NULL,
    root_key BYTEA NOT NULL UNIQUE,
    custody TEXT NOT NULL CHECK (custody IN ('self_custody','encrypted_backup','managed_recovery')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE devices (
    account_id UUID NOT NULL REFERENCES accounts ON DELETE CASCADE,
    id UUID NOT NULL,
    public_key BYTEA NOT NULL,
    certificate BYTEA NOT NULL,
    PRIMARY KEY (account_id,id)
);
CREATE TABLE sessions (
    token_hash BYTEA PRIMARY KEY CHECK (octet_length(token_hash)=32),
    account_id UUID NOT NULL REFERENCES accounts ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_expiry ON sessions(expires_at);
CREATE TABLE connected_identifiers (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts ON DELETE CASCADE,
    provider TEXT COLLATE "C" NOT NULL,
    issuer TEXT COLLATE "C" NOT NULL,
    subject TEXT COLLATE "C" NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    verified_at TIMESTAMPTZ,
    verification_method TEXT,
    CHECK ((verified_at IS NULL) = (verification_method IS NULL)),
    UNIQUE (account_id, provider, issuer, subject)
);
CREATE UNIQUE INDEX verified_identifier_owner ON connected_identifiers(provider,issuer,subject) WHERE verified_at IS NOT NULL;
