#!/usr/bin/env bash
# Gives aura-gateway its own zauth login so it can call zpay without a shared
# key. Runbook: docs/integration/service-token-setup.md
#
# What it does, safe to re-run (it picks up where it stopped):
#   1. Creates aura-gateway's zauth identity and writes its secret to
#      $CREDENTIAL (skipped when that file already exists).
#   2. Prints the SERVICE_CLIENTS value to paste into Vercel, then waits
#      until zauth hands aura-gateway a `zpay` token.
#   3. Shows the token's claims and asks zpay whether it accepts it.
# It never prints the token or the machine key.
#
# Usage: ./scripts/setup-aura-gateway-token.sh
#   CREDENTIAL=/path/file   where the secret goes (default ~/aura-gateway.credential)
#   ZAUTH_URL, ZPAY_URL     default https://zauth.zero.tech, https://zpay.zero.tech
#   ZPAY_ISSUER             the `iss` zpay expects (default ZAUTH_URL, zpay's setting)

set -euo pipefail

ZAUTH_URL="${ZAUTH_URL:-https://zauth.zero.tech}"
ZPAY_URL="${ZPAY_URL:-https://zpay.zero.tech}"
ZPAY_ISSUER="${ZPAY_ISSUER:-$ZAUTH_URL}"
CREDENTIAL="${CREDENTIAL:-$HOME/aura-gateway.credential}"
AUDIENCE="zpay"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

die() {
    echo "ERROR: $*" >&2
    exit 1
}

zid_client() {
    cargo run -q --manifest-path "$ROOT/Cargo.toml" -p zid-client -- \
        --server "$ZAUTH_URL" "$@"
}

# Step 1: the identity and its credential file.
ensure_identity() {
    if [ -e "$CREDENTIAL" ]; then
        echo "Using the existing credential $CREDENTIAL"
        return
    fi
    echo "Creating aura-gateway's identity on $ZAUTH_URL (first build takes a few minutes)..."
    zid_client create-service-identity --name aura-gateway \
        --audience "$AUDIENCE" --out "$CREDENTIAL" >/dev/null
    echo "Secret written to $CREDENTIAL (mode 0600). Keep it until step 3."
}

identity_id() {
    sed -n 's/^ZAUTH_IDENTITY_ID=//p' "$CREDENTIAL"
}

# Prints the access token on success. On failure prints nothing and returns
# 2 for "zauth refuses: not registered yet" (403), 1 for anything else.
fetch_token() {
    local out err
    err="$(mktemp)"
    if out="$(zid_client service-token --audience "$AUDIENCE" \
        --credential-file "$CREDENTIAL" 2>"$err")"; then
        rm -f "$err"
        jq -r '.access_token' <<<"$out"
        return 0
    fi
    if grep -q '403' "$err"; then
        rm -f "$err"
        return 2
    fi
    cat "$err" >&2
    rm -f "$err"
    return 1
}

print_vercel_step() {
    local entry
    entry="$(jq -cn --arg id "$(identity_id)" --arg aud "$AUDIENCE" \
        '[{client_id: "aura-gateway", identity_id: $id, audience: $aud}]')"
    cat <<EOF

Step 2, Vercel dashboard: zauth project > Settings > Environment Variables,
Production. Add (or, if it exists, add this object to its list):

  Name:  SERVICE_CLIENTS
  Value: $entry

Then Deployments > latest production deployment > Redeploy.
EOF
}

# Step 2: wait until zauth issues the token. Sets TOKEN.
wait_for_token() {
    local status=0
    TOKEN="$(fetch_token)" || status=$?
    while [ "$status" -ne 0 ]; do
        [ "$status" -eq 2 ] || die "could not get a token from $ZAUTH_URL (see above)"
        print_vercel_step
        [ -t 0 ] || die "zauth does not know aura-gateway yet; re-run this after the redeploy"
        read -r -p $'\nPress Enter once the redeploy is live (Ctrl-C to stop) '
        status=0
        TOKEN="$(fetch_token)" || status=$?
        [ "$status" -ne 2 ] || echo "zauth still refuses aura-gateway (403)."
    done
    echo "zauth issues aura-gateway a $AUDIENCE token."
}

jwt_claims() {
    local payload
    payload="$(cut -d. -f2 <<<"$1" | tr '_-' '/+')"
    while [ $((${#payload} % 4)) -ne 0 ]; do payload="$payload="; done
    base64 -d <<<"$payload"
}

http_status() {
    printf 'Authorization: Bearer %s\n' "$TOKEN" |
        curl -s -o /dev/null -m 15 -w '%{http_code}' -H @- "$@"
}

# Step 3: what the token says, and what zpay thinks of it. Sets ZPAY_TOKEN_OK
# and ZPAY_ALLOWED.
check_token() {
    local claims session usage
    claims="$(jwt_claims "$TOKEN")"
    ISSUER="$(jq -r '.iss' <<<"$claims")"
    echo
    jq -r '"Token: aud \(.aud | join(",")), iss \(.iss), sub \(.sub), lifetime \(.exp - .iat) s"' <<<"$claims"
    [ "$ISSUER" = "$ZPAY_ISSUER" ] ||
        echo "  Note: zpay expects iss $ZPAY_ISSUER; zpay must set auth_issuer to $ISSUER."

    session="$(http_status "$ZPAY_URL/operator/api/session")"
    case "$session" in
    403) ZPAY_TOKEN_OK=yes && echo "zpay accepts the token (issuer and audience match)." ;;
    401) ZPAY_TOKEN_OK=no && echo "zpay refuses the token: it still expects audience z-billing, or another issuer." ;;
    *) ZPAY_TOKEN_OK=no && echo "zpay answered $session to the token check; try again later." ;;
    esac

    usage="$(http_status -X POST -H 'content-type: application/json' -d '{}' \
        "$ZPAY_URL/v1/usage/check")"
    # The body is empty on purpose: zpay checks the caller before the body,
    # so 400/415/422 means "let in" and nothing is read or charged.
    case "$usage" in
    400 | 415 | 422) ZPAY_ALLOWED=yes && echo "zpay lets aura-gateway call its billing endpoints." ;;
    401 | 403) ZPAY_ALLOWED=no ;;
    *) ZPAY_ALLOWED=no && echo "zpay answered $usage to the billing check; try again later." ;;
    esac
}

print_remaining() {
    echo
    if [ "$ZPAY_TOKEN_OK" = no ] || [ "$ZPAY_ALLOWED" = no ]; then
        echo "Left for a #zpay agent (one PR in crates/z-billing-service/src/settings.rs):"
        [ "$ZPAY_TOKEN_OK" = yes ] || echo "  - PRODUCTION.auth_audience = \"$AUDIENCE\""
        [ "$ISSUER" = "$ZPAY_ISSUER" ] || echo "  - PRODUCTION.auth_issuer = Some(\"$ISSUER\")"
        [ "$ZPAY_ALLOWED" = yes ] || echo "  - AURA_GATEWAY.identity_id = $(identity_id)"
        echo "Re-run this script after zpay deploys to confirm."
    else
        echo "zauth and zpay are ready."
    fi
    cat <<EOF

Step 3, aura-gateway's hosting (once it runs the zauth billing client):
set these and then delete $CREDENTIAL:
  ZAUTH_URL=$ZAUTH_URL
  ZAUTH_AUDIENCE=$AUDIENCE
  ZAUTH_IDENTITY_ID, ZAUTH_MACHINE_ID, ZAUTH_MACHINE_KEY (secret): the three lines of $CREDENTIAL
EOF
}

main() {
    local tool
    for tool in cargo curl jq base64; do
        command -v "$tool" >/dev/null || die "$tool is required"
    done
    ensure_identity
    echo "aura-gateway's identity: $(identity_id)"
    wait_for_token
    check_token
    print_remaining
}

main "$@"
