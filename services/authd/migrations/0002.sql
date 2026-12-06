CREATE TABLE developer_clients (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    name text NOT NULL,
    redirect_uri text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX developer_clients_owner ON developer_clients(owner_id);
CREATE TABLE authorization_codes (
    digest bytea PRIMARY KEY, client_id uuid NOT NULL REFERENCES developer_clients ON DELETE CASCADE,
    session_hash bytea NOT NULL REFERENCES sessions ON DELETE CASCADE,
    challenge text NOT NULL, nonce text NOT NULL, redirect_uri text NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX authorization_codes_expiry ON authorization_codes(expires_at);
CREATE INDEX authorization_codes_session ON authorization_codes(session_hash);
CREATE TABLE developer_tokens (
    digest bytea PRIMARY KEY, client_id uuid NOT NULL REFERENCES developer_clients ON DELETE CASCADE,
    session_hash bytea NOT NULL REFERENCES sessions ON DELETE CASCADE, expires_at timestamptz NOT NULL
);
CREATE INDEX developer_tokens_session ON developer_tokens(session_hash);
CREATE TABLE legacy_bindings (
    source text NOT NULL, legacy_id text NOT NULL, account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    PRIMARY KEY(source,legacy_id), UNIQUE(source,account_id)
);
CREATE TABLE email_challenges (
    id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    address_hash bytea NOT NULL, email text NOT NULL, tag bytea NOT NULL,
    attempts integer NOT NULL DEFAULT 0, created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX email_challenges_time ON email_challenges(created_at);
CREATE TABLE migration_consents (
    account_id uuid PRIMARY KEY REFERENCES accounts ON DELETE CASCADE, legacy_id text NOT NULL,
    consented_at timestamptz NOT NULL DEFAULT now()
);
