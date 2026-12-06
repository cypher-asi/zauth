#!/usr/bin/env bash
# Build the gateway and the diagnostic TLS client without elliptic-curve support.
set -euo pipefail
destination=${1:?supply an absolute installation prefix}
[[ "$destination" = /* ]]
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
checkout() {
  git init -q "$2"
  git -C "$2" fetch -q --depth 1 "$1" "$3"
  git -C "$2" checkout -q --detach FETCH_HEAD
  test "$(git -C "$2" rev-parse HEAD)" = "$3"
}
checkout https://github.com/openssl/openssl.git "$work/tls" c8bd5a57108599ac650bbae77fcabe3109dab2e8
checkout https://github.com/nginx/nginx.git "$work/nginx" 07c14df1341e261a400b37970eca8cfa275854c0
jobs=${JOBS:-4}
cd "$work/tls"
./Configure no-ec no-shared no-tests --prefix="$destination/tls" --libdir=lib
make -j"$jobs"; make install_sw
cd "$work/nginx"
./auto/configure --prefix="$destination/gateway" --with-http_ssl_module --without-http_rewrite_module --without-http_gzip_module --with-cc-opt="-I$destination/tls/include" --with-ld-opt="-L$destination/tls/lib"
make -j"$jobs"; make install
if "$destination/tls/bin/openssl" list -tls1_3 -tls-groups | grep -Eiq '25519|448|secp|brainpool'; then exit 1; fi
