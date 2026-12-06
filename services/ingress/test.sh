#!/usr/bin/env bash
# This test starts the actual ingress and verifies its externally observed policy.
set -euo pipefail
cd "$(dirname "$0")/.."
tls=${TEST_PQ_OPENSSL:?}
gateway=${TEST_PQ_NGINX:?}
work=$(mktemp -d)
trap 'if [[ -f "$work/nginx.pid" ]]; then kill "$(cat "$work/nginx.pid")" 2>/dev/null || true; fi; rm -rf "$work"' EXIT
export OPENSSL_CONF=/dev/null
umask 077
"$tls" req -x509 -newkey ML-DSA-87 -nodes -subj /CN=ZERO-Test-CA -addext basicConstraints=critical,CA:TRUE -keyout "$work/ca.key" -out "$work/ca.pem" -days 1
"$tls" req -new -newkey ML-DSA-87 -nodes -subj /CN=auth.example.test -keyout "$work/server.key" -out "$work/server.csr"
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'subjectAltName=DNS:auth.example.test' 'extendedKeyUsage=serverAuth' 'keyUsage=critical,digitalSignature' >"$work/ext"
"$tls" x509 -req -in "$work/server.csr" -CA "$work/ca.pem" -CAkey "$work/ca.key" -days 1 -extfile "$work/ext" -out "$work/server.pem"
python3 ingress/render.py --trust "$work/ca.pem" --openssl "$tls" --hostname auth.example.test --port 19443 --certificate "$work/server.pem" --key "$work/server.key" --runtime "$work" --auth-socket "$work/auth.sock" --vault-socket "$work/vault.sock" --web-root "$PWD/web" > "$work/nginx.conf"
"$gateway" -p "$work" -c "$work/nginx.conf"
args=(-connect 127.0.0.1:19443 -servername auth.example.test -verify_hostname auth.example.test -verify_return_error -CAfile "$work/ca.pem")
printf 'GET / HTTP/1.0\r\nHost: auth.example.test\r\n\r\n' | "$tls" s_client "${args[@]}" -tls1_3 -groups MLKEM1024 -sigalgs mldsa87 -quiet -ign_eof >"$work/answer" 2>"$work/verify" || { cat "$work/verify"; exit 1; }
grep -q '200 OK' "$work/answer"
grep -q 'Your ZERO account' "$work/answer"
for opts in '-tls1_3 -groups ffdhe3072' '-tls1_3 -sigalgs rsa_pss_rsae_sha256' '-tls1_2'; do
  if "$tls" s_client "${args[@]}" $opts </dev/null >/dev/null 2>&1; then echo "Unexpected handshake: $opts" >&2; exit 1; fi
done
if "$tls" s_client -connect 127.0.0.1:19443 -servername auth.example.test -verify_hostname wrong.example.test -verify_return_error -CAfile "$work/ca.pem" </dev/null >/dev/null 2>&1; then exit 1; fi
