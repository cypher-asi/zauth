#!/usr/bin/env bash
# All database state and keys live in a disposable private directory.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$(pg_config --bindir):$PATH"
work=$(mktemp -d)
auth_pid=
vault_pid=
cleanup() {
    if [[ -n "$auth_pid" ]]; then kill "$auth_pid" 2>/dev/null || true; fi
    if [[ -n "$vault_pid" ]]; then kill "$vault_pid" 2>/dev/null || true; fi
    pg_ctl -D "$work/pg" -m immediate stop >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT
umask 077
mkdir "$work/auth" "$work/vault" "$work/db"
initdb -D "$work/pg" --no-locale -A trust >/dev/null
pg_ctl -D "$work/pg" -l "$work/postgres.log" -o "-k $work/db -c listen_addresses=''" -w start
export PGHOST="$work/db"
createdb auth
createdb vault
export ZERO_AUTH_DATABASE_URL="host=$PGHOST dbname=auth"
export ZERO_VAULT_DATABASE_URL="host=$PGHOST dbname=vault"
export ZERO_AUTH_ZOS_CLIENT_ID="acfea20a-abb7-4545-88d9-e61b4197f85b"
export ZERO_AUTH_AUDIENCE="https://auth.example.test"
export ZERO_VAULT_AUDIENCE="https://vault.example.test"
export ZERO_AUTH_SOCKET="$work/auth/http.sock"
export ZERO_VAULT_SOCKET="$work/vault/http.sock"
export ZERO_AUTH_SIGNING_SEED_FILE="$work/auth/seed"
export ZERO_AUTH_OIDC_SEED_FILE="$work/auth/oidc"
head -c 32 /dev/urandom >"$ZERO_AUTH_OIDC_SEED_FILE"
export ZERO_VAULT_KEK_FILE="$work/vault/key"
export ZERO_VAULT_AUTH_PUBLIC_KEY_FILE="$work/vault/issuer.pub"
export ZERO_VAULT_RECEIPT_SEED_FILE="$work/vault/receipt"
export ZERO_AUTH_VAULT_PUBLIC_KEY_FILE="$work/auth/vault.pub"
head -c 32 /dev/urandom >"$ZERO_VAULT_RECEIPT_SEED_FILE"
export ZERO_AUTH_MAILER="$work/test-mailer"
export TEST_MAIL_CAPTURE="$work/test-mail.json"
export ZERO_AUTH_EMAIL_KEY_FILE="$work/auth/email-key"
head -c 32 /dev/urandom >"$ZERO_AUTH_EMAIL_KEY_FILE"
printf '#!/bin/sh\ncat > "%s"\n' "$TEST_MAIL_CAPTURE" > "$ZERO_AUTH_MAILER"
chmod 700 "$ZERO_AUTH_MAILER"
head -c 32 /dev/urandom >"$ZERO_AUTH_SIGNING_SEED_FILE"
head -c 32 /dev/urandom >"$ZERO_VAULT_KEK_FILE"
cargo build --locked --workspace
target_dir=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
"$target_dir/debug/zero-authd" public-key > "$ZERO_VAULT_AUTH_PUBLIC_KEY_FILE"
"$target_dir/debug/zero-auth-vaultd" public-key > "$ZERO_AUTH_VAULT_PUBLIC_KEY_FILE"
"$target_dir/debug/zero-authd" & auth_pid=$!
"$target_dir/debug/zero-auth-vaultd" & vault_pid=$!
for path in "$ZERO_AUTH_SOCKET" "$ZERO_VAULT_SOCKET"; do
    for _ in {1..100}; do [[ -S "$path" ]] && break; sleep .1; done
    [[ -S "$path" ]]
done
if ZERO_VAULT_DATABASE_URL="$ZERO_AUTH_DATABASE_URL" ZERO_VAULT_SOCKET="$work/vault/wrong.sock" timeout 5 "$target_dir/debug/zero-auth-vaultd" 2>"$work/mismatch.log"; then
    echo 'Vault accepted auth database' >&2; exit 1
fi
grep -q 'database belongs to another service' "$work/mismatch.log"
cargo test --locked -p zero-authd --test protocol -- --ignored
psql -X -v ON_ERROR_STOP=1 -d auth -f tests/identifiers.sql >/dev/null
test "$(psql -XAt -d vault -c 'SELECT count(*) FROM vault_entries')" = 2
tests/migration.sh
if [[ "${TEST_BROWSER:-0}" == 1 ]]; then node tests/browser/flow.mjs; fi

# Rewrap both legacy and current rows. The second pass must be a no-op.
head -c 32 /dev/urandom >"$work/vault/next-key"
ZERO_VAULT_PREVIOUS_KEK_FILE="$ZERO_VAULT_KEK_FILE" ZERO_VAULT_KEK_FILE="$work/vault/next-key" "$target_dir/debug/zero-auth-vaultd" rewrap
ZERO_VAULT_KEK_FILE="$work/vault/next-key" "$target_dir/debug/zero-auth-vaultd" rewrap | grep -q 'Rewrapped 0 records'
