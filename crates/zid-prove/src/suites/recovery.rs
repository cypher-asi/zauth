//! Recovery: rebuild the identity key from 3 of 5 Neural Shards on a new
//! device, recover without a session, then sign out everywhere.

use anyhow::{bail, Result};
use serde_json::{json, Value};
use zid_crypto::sign_recovery;

use crate::api::{field, short};
use crate::ctx::{identity_of, machine_session, Ctx, Session};
use crate::keys::{machine_capabilities, Machine};
use crate::suites::self_custody::SelfCustodyRun;

pub async fn run(ctx: &mut Ctx, identity: &SelfCustodyRun) {
    ctx.report
        .section("Recovery from Neural Shards (no session needed)");
    let device = format!("{} recovery device", ctx.label());
    let prepared = prepare(identity, &device);
    let Some((machine, body)) = ctx.report.keep(
        "Rebuild the identity key from 3 of 5 shards and sign a recovery",
        prepared,
    ) else {
        return;
    };
    let recovered = recover(ctx, &body).await;
    if !ctx
        .report
        .check("POST /v1/identity/recovery adds the new device", recovered)
    {
        return;
    }
    let replay = replay(ctx, &body).await;
    ctx.report
        .check("Replaying the same signed recovery is refused", replay);
    let session = ctx.report.keep(
        "The recovered device logs in; the lost device cannot",
        after_recovery(ctx, identity, &machine).await,
    );
    if let Some(session) = session {
        let all = revoke_all(ctx, identity, &session).await;
        ctx.report
            .check("POST /v1/session/revoke-all signs out every session", all);
    }
}

fn prepare(identity: &SelfCustodyRun, device: &str) -> Result<((Machine, Value), String)> {
    let keys = &identity.keys;
    let identity_key = keys.rebuild_from_shards()?;
    let machine = Machine::generate(&keys.identity_id, device)?;
    let proof = sign_recovery(
        &identity_key,
        &keys.identity_id,
        &machine.machine_id,
        &machine.public_key(),
        machine_capabilities(),
    )?;
    let body = json!({
        "identity_id": keys.identity_id,
        "machine_key": machine.to_json(),
        "timestamp": proof.timestamp,
        "nonce": hex::encode(proof.nonce),
        "signature": hex::encode(&proof.signature),
    });
    let detail = format!("new machine {}", machine.machine_id);
    Ok(((machine, body), detail))
}

async fn recover(ctx: &Ctx, body: &Value) -> Result<String> {
    let reply = ctx
        .api
        .post("/v1/identity/recovery", None, body)
        .await?
        .expect(200)?;
    Ok(format!("machine {}", field(&reply, "machine_id")?))
}

async fn replay(ctx: &Ctx, body: &Value) -> Result<String> {
    let reply = ctx.api.post("/v1/identity/recovery", None, body).await?;
    if reply.status < 400 {
        bail!("replay accepted: {}", short(&reply.body));
    }
    Ok(format!("HTTP {} {}", reply.status, reply.error_code()))
}

async fn after_recovery(
    ctx: &Ctx,
    identity: &SelfCustodyRun,
    machine: &Machine,
) -> Result<(Session, String)> {
    let session = machine_session(&ctx.api, machine).await?;
    let me = identity_of(&ctx.api, &session.access_token).await?;
    if field(&me, "identity_id")? != identity.keys.identity_id.to_string() {
        bail!("recovered device reached another identity");
    }
    let old = match machine_session(&ctx.api, &identity.keys.machine).await {
        Ok(_) => bail!("the lost device still logs in after recovery"),
        Err(error) => format!("{error}"),
    };
    Ok((session, format!("same identity; lost device: {old}")))
}

async fn revoke_all(ctx: &Ctx, identity: &SelfCustodyRun, session: &Session) -> Result<String> {
    let reply = ctx
        .api
        .post("/v1/session/revoke-all", session.token(), &json!({}))
        .await?;
    if reply.status != 204 {
        bail!("revoke-all HTTP {}: {}", reply.status, short(&reply.body));
    }
    ctx.api
        .get("/v1/identity", session.token())
        .await?
        .expect_error(401)?;
    ctx.api
        .get("/v1/identity", identity.session.token())
        .await?
        .expect_error(401)?;
    Ok("both the new and the original session now get 401".to_string())
}
