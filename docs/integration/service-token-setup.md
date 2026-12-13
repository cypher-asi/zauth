# Production setup: aura-gateway's service token

This gives aura-gateway its own zauth login, so it can call zpay's billing
endpoints with a short-lived token. zpay no longer accepts the shared API key
aura-gateway sends today.

## Do I have to do this now?

- **Nothing breaks if you wait.** zauth ignores the feature until
  `SERVICE_CLIENTS` is set. zpay already refuses aura-gateway's old API key
  (401 today). Waiting changes nothing; it only keeps aura-gateway off zpay.
- **zpay's `AUTH_AUDIENCE=zpay` is not urgent on its own.** No zauth token
  reaches zpay today. zauth now issues zpay tokens with the audience `zpay`,
  but zpay still expects `z-billing`. So the change has to land before the
  token can work, and before zpay turns on "Continue with zero sign in" for
  its operator console. It is a one-line code change in zpay, not a setting
  you change. It goes in the same zpay PR as aura-gateway's ID (below).

## Your three steps

1. **Terminal**, on a trusted machine with this repo checked out:

   ```sh
   ./scripts/setup-aura-gateway-token.sh
   ```

   It creates aura-gateway's identity, saves the secret to
   `~/aura-gateway.credential`, and prints a `SERVICE_CLIENTS` value. Leave it
   running.

2. **Vercel dashboard**, zauth project: Settings > Environment Variables >
   Production. Add `SERVICE_CLIENTS` with the printed value, then open the
   latest production deployment and click Redeploy. Press Enter in the
   script. It confirms zauth issues the token, asks zpay whether it accepts
   the token, and lists what zpay still needs.

3. **aura-gateway's hosting**, after the agent work below: set the five
   variables the script printed (`ZAUTH_URL`, `ZAUTH_AUDIENCE`,
   `ZAUTH_IDENTITY_ID`, `ZAUTH_MACHINE_ID`, `ZAUTH_MACHINE_KEY`), deploy, then
   delete `~/aura-gateway.credential`.

## Agent work in between (not yours)

- **zpay** (a #zpay agent, `crates/z-billing-service/src/settings.rs`): one
  PR that sets `auth_audience` to `zpay` and `AURA_GATEWAY.identity_id` to
  the ID the script printed. If the script asks for it, the same PR also sets
  `auth_issuer`. Once zpay deploys, re-run the script. It should end with
  "zauth and zpay are ready".
- **aura-gateway**: merge its zauth billing client (zpay repo branch
  `aura/aura-gateway-zauth-handoff-eng201`, commit `4e06b13`) and point
  `Z_BILLING_URL` at `https://zpay.zero.tech`. Ship this last: until zpay
  accepts the token, aura-gateway would refuse paid requests with
  `503 BILLING_UNAVAILABLE`.

## Undo

In Vercel, add `"disabled": true` to the aura-gateway entry of
`SERVICE_CLIENTS` and redeploy. aura-gateway's tokens stop working at zpay's
next check. Details: [service-clients.md](service-clients.md).
