#!/usr/bin/env bash
# Produce one relocatable archive from the three verified CI outputs.
set -euo pipefail
cd "$(dirname "$0")/.."
artifacts=${1:?absolute input artifact directory}
output=${2:?absolute output directory}
[[ "$artifacts" == /* && "$output" == /* ]]
mkdir -p "$output"
work=$(mktemp -d);trap 'rm -rf "$work"' EXIT
base="$work/zero-auth"
mkdir -p "$base/bin" "$base/gateway/sbin" "$base/tls/bin" "$base/web"
install -m755 "$artifacts/server/zero-authd" "$artifacts/server/zero-auth-vaultd" "$base/bin/"
install -m755 "$artifacts/ingress/nginx" "$base/gateway/sbin/"
install -m755 "$artifacts/ingress/openssl" "$base/tls/bin/"
cp -R "$artifacts/web/." "$base/web/"
cp -R migration integrations ingress mail PLAN.md OPERATIONS.md "$base/"
test -s "$base/web/dist/zero_auth_browser_bg.wasm"
tar -C "$work" -czf "$output/zero-auth-linux-x86_64.tar.gz" zero-auth
(cd "$output" && sha256sum zero-auth-linux-x86_64.tar.gz > SHA256SUMS)
