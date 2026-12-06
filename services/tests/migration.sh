#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export PGDATABASE=auth
account=$(psql -XAtqc 'SELECT id FROM accounts ORDER BY id LIMIT 1')
legacy=0a745414-065b-4cba-8468-4ebdb3c43271
wrong=1a91d6bb-f7cb-4247-9246-f5e4e5ef1ae2
printf '{"legacy_id":"%s","account_id":"%s","evidence_ref":"fixture/1"}\n' "$legacy" "$account" >"$dir/review"
printf '{"legacy_id":"%s","identifiers":[{"provider":"matrix","issuer":"migration.example","subject":"@Case:migration.example"}]}\n' "$legacy" > "$dir/source"
printf '{"legacy_id":"%s","identifiers":[]}\n' "$wrong" >> "$dir/source"
run(){ python3 migration/import.py --export "$dir/source" --approved-bindings "$dir/review" "$@"; }
run >"$dir/unbound"
grep -q 'awaiting_zid_consent' "$dir/unbound"
psql -Xqc "INSERT INTO migration_consents(account_id,legacy_id) VALUES('$account','$legacy')"
run >"$dir/dry"
grep -q 'awaiting_legacy_binding' "$dir/dry"
test "$(psql -XAtqc "SELECT count(*) FROM legacy_bindings")" = 0
run --apply >"$dir/first"; run --apply >"$dir/second"
test "$(psql -XAtqc "SELECT count(*) FROM connected_identifiers WHERE issuer='migration.example' AND verified_at IS NULL")" = 1
test "$(psql -XAtqc "SELECT count(*) FROM legacy_bindings WHERE legacy_id='$legacy'")" = 1
