CREATE TABLE email_logins (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL,
    device_id uuid NOT NULL,
    identifier_id uuid NOT NULL REFERENCES connected_identifiers(id) ON DELETE CASCADE,
    method text NOT NULL CHECK (method IN ('code','link')),
    tag bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    attempts integer NOT NULL DEFAULT 0,
    approved boolean NOT NULL DEFAULT false,
    consumed boolean NOT NULL DEFAULT false,
    FOREIGN KEY(account_id,device_id) REFERENCES devices(account_id,id) ON DELETE CASCADE
);
CREATE INDEX email_logins_owner_time ON email_logins(account_id,created_at);
CREATE INDEX email_logins_time ON email_logins(created_at);
