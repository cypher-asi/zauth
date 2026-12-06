#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
names=$(mktemp)
trap 'rm -f "$names"' EXIT
cargo tree --locked --workspace --target all --edges normal,build --prefix none --format '{p}' | awk 'NF {print $1}' | LC_ALL=C sort -u > "$names"
diff -u dependency-names.txt "$names"
if grep -Ex '(.*(25519|448|secp|elliptic|openssl|rustls|sodium|dalek|aws-lc|ecdsa|bls12|edwards|ristretto).*|ring|p192|p224|p256|p384|p521|k256|bp256|bp384|sm2|blst|primeorder|sec1|group|pairing|ark-ec|rsa|dsa|x-wing|schnorrkel|boring(-sys)?|native-tls|mbedtls|hpke)' "$names"; then
    echo 'Forbidden public-key dependency in service build' >&2
    exit 1
fi
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace --release
