use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use serde_json::{Value, json};
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};
use uuid::Uuid;
use zero_auth_common::{Custody, digest, transcript};
use zid::{
    EncapBundle, IdentityId, IdentitySigningKey, MachineCertificate, MachineId,
    MachineKeyCapabilities as Caps, NeuralKey, SigningContext, derive_identity_signing_key,
    derive_machine_keypair,
};

struct Client {
    socket: String,
    audience: String,
}
impl Client {
    fn service(name: &str) -> Self {
        Self {
            socket: env::var(format!("ZERO_{name}_SOCKET")).unwrap(),
            audience: env::var(format!("ZERO_{name}_AUDIENCE")).unwrap(),
        }
    }
    fn request(
        &self,
        method: &str,
        path: &str,
        body: &Value,
        token: Option<&str>,
        expected: u16,
    ) -> Value {
        let mut cmd = Command::new("curl");
        cmd.args([
            "--disable",
            "--silent",
            "--show-error",
            "--noproxy",
            "*",
            "--max-time",
            "10",
            "--unix-socket",
            &self.socket,
            "-X",
            method,
            "-H",
            "Content-Type: application/json",
            "-w",
            "\n%{response_code}",
        ]);
        if let Some(t) = token {
            cmd.args(["-H", &format!("Authorization: Bearer {t}")]);
        }
        if !body.is_null() {
            cmd.args(["--data-binary", "@-"]);
        }
        let mut child = cmd
            .arg(format!("http://localhost{path}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        if !body.is_null() {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(body.to_string().as_bytes())
                .unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let raw = String::from_utf8(out.stdout).unwrap();
        let (body, status) = raw.rsplit_once('\n').unwrap();
        assert_eq!(status.parse::<u16>().unwrap(), expected, "{method} {path}");
        if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(body).unwrap_or_else(|_| Value::String(body.to_owned()))
        }
    }
    fn challenge(&self, action: &str) -> Vec<u8> {
        let c = self.request(
            "POST",
            &format!("/v1/challenges/{action}"),
            &Value::Null,
            None,
            200,
        );
        assert_eq!(c["audience"], self.audience);
        hex::decode(c["challenge"].as_str().unwrap()).unwrap()
    }
}
fn sign(signer: &IdentitySigningKey, action: &str, msg: &[u8]) -> String {
    hex::encode(
        signer
            .sign(&SigningContext::identity(action).unwrap(), msg)
            .unwrap()
            .to_bytes(),
    )
}
fn bytes(obj: &Value, key: &str) -> Vec<u8> {
    hex::decode(obj[key].as_str().unwrap()).unwrap()
}

fn device_login(
    auth: &Client,
    account: Uuid,
    device: MachineId,
    machine: &zid::MachineKeyPair,
) -> Value {
    let n = auth.challenge("login");
    let msg = transcript(
        &auth.audience,
        "login",
        &[&n, account.as_bytes(), device.as_bytes()],
    );
    let sig = machine
        .sign(&SigningContext::machine("login").unwrap(), &msg)
        .unwrap();
    json!({"account_id":account,"device_id":Uuid::from_bytes(*device.as_bytes()),"challenge":hex::encode(n),"signature":hex::encode(sig.to_bytes())})
}

fn replace_lost_device(auth: &Client, account: Uuid, backup: &[u8], old_token: Option<&str>) {
    let identity = IdentityId::new(backup[..16].try_into().unwrap());
    let recovered_seed = NeuralKey::from_bytes(backup[16..].try_into().unwrap());
    let restored = derive_identity_signing_key(&recovered_seed, identity).unwrap();
    let device = MachineId::new(*Uuid::new_v4().as_bytes());
    let machine = derive_machine_keypair(
        &NeuralKey::generate().unwrap(),
        identity,
        device,
        0,
        Caps::FULL_DEVICE,
    )
    .unwrap();
    let key = machine.public_key().to_bytes();
    let cert = MachineCertificate::issue(
        &restored,
        identity,
        &machine.public_key(),
        device,
        0,
        Caps::FULL_DEVICE,
    )
    .unwrap()
    .to_bytes();
    let n = auth.challenge("replace-device");
    let msg = transcript(
        &auth.audience,
        "replace-device",
        &[&n, account.as_bytes(), &key, &cert],
    );
    let mut replacement = json!({"account_id":account,"machine_key":hex::encode(key),"certificate":hex::encode(cert),"challenge":hex::encode(n),"signature":sign(&IdentitySigningKey::from_seed(&[1;32]),"replace-device",&msg)});
    auth.request("POST", "/v1/devices/replace", &replacement, old_token, 401);
    replacement["signature"] = json!(sign(&restored, "replace-device", &msg));
    auth.request("POST", "/v1/devices/replace", &replacement, None, 204);
    auth.request("POST", "/v1/devices/replace", &replacement, None, 401);
    auth.request("GET", "/v1/me", &Value::Null, old_token, 401);
    let login = device_login(auth, account, device, &machine);
    let session = auth.request("POST", "/v1/login", &login, None, 200);
    auth.request(
        "GET",
        "/v1/me",
        &Value::Null,
        session["access_token"].as_str(),
        200,
    );
}

#[test]
#[ignore = "requires two running daemons and disposable PostgreSQL databases; run tests/postgres.sh"]
fn native_login_identifiers_and_custody() {
    let auth = Client::service("AUTH");
    let vault = Client::service("VAULT");
    let mut previous_link = None;
    for mode in [
        Custody::SelfCustody,
        Custody::EncryptedBackup,
        Custody::ManagedRecovery,
    ] {
        let seed = NeuralKey::generate().unwrap();
        let identity = IdentityId::new(*Uuid::new_v4().as_bytes());
        let device = MachineId::new(*Uuid::new_v4().as_bytes());
        let root = derive_identity_signing_key(&seed, identity).unwrap();
        let root_key = root.verifying_key().to_bytes();
        let machine =
            derive_machine_keypair(&seed, identity, device, 0, Caps::FULL_DEVICE).unwrap();
        let pubkey = machine.public_key().to_bytes();
        let cert = MachineCertificate::issue(
            &root,
            identity,
            &machine.public_key(),
            device,
            0,
            Caps::FULL_DEVICE,
        )
        .unwrap()
        .to_bytes();
        let n = auth.challenge("enroll");
        let msg = transcript(
            &auth.audience,
            "enroll",
            &[&n, &root_key, &pubkey, &cert, mode.label().as_bytes()],
        );
        let enrollment = json!({"challenge":hex::encode(n),"root_key":hex::encode(&root_key),"machine_key":hex::encode(pubkey),"certificate":hex::encode(cert),"custody":mode,"signature":sign(&root,"enroll",&msg)});
        let result = auth.request("POST", "/v1/accounts", &enrollment, None, 201);
        auth.request("POST", "/v1/accounts", &enrollment, None, 401);
        let id = Uuid::parse_str(result["account_id"].as_str().unwrap()).unwrap();
        let login = device_login(&auth, id, device, &machine);
        let session = auth.request("POST", "/v1/login", &login, None, 200);
        auth.request("POST", "/v1/login", &login, None, 401);
        let token = session["access_token"].as_str();
        assert_eq!(
            auth.request("GET", "/v1/me", &Value::Null, token, 200)["custody"],
            mode.label()
        );
        let ids = "/v1/me/identifiers";
        let external = json!({"provider":"matrix","issuer":"matrix.example","subject":"@Alice:matrix.example"});
        assert_eq!(
            auth.request("GET", ids, &Value::Null, token, 200),
            json!([])
        );
        if let Some(ref prev) = previous_link {
            auth.request("DELETE", &format!("{ids}/{prev}"), &Value::Null, token, 404);
        }
        let link = auth.request("POST", ids, &external, token, 201);
        assert_eq!(link["verified"], false);
        auth.request("POST", ids, &external, token, 409);
        let mut forged = external.clone();
        forged["verified"] = json!(true);
        auth.request("POST", ids, &forged, token, 422);
        assert_eq!(
            auth.request("GET", ids, &Value::Null, token, 200)[0]["subject"],
            external["subject"]
        );
        previous_link = Some(link["id"].as_str().unwrap().to_owned());
        if mode == Custody::SelfCustody {
            auth.request("POST", "/v1/custody-grant", &Value::Null, token, 401);
        } else {
            let grant = auth.request("POST", "/v1/custody-grant", &Value::Null, token, 200);
            let guardian = IdentitySigningKey::from_seed(&zero_auth_common::random32().unwrap());
            let recovery = guardian.verifying_key().to_bytes();
            let n = vault.challenge("vault-enroll");
            let backup_key = zero_auth_common::random32().unwrap();
            let backup = [identity.as_bytes().as_slice(), seed.as_bytes().as_slice()].concat();
            let data = match mode {
                Custody::EncryptedBackup => {
                    let iv = zero_auth_common::random32().unwrap();
                    let ct = XChaCha20Poly1305::new((&backup_key).into())
                        .encrypt(XNonce::from_slice(&iv[..24]), backup.as_slice())
                        .unwrap();
                    [&iv[..24], ct.as_slice()].concat()
                }
                _ => seed.as_bytes().to_vec(),
            };
            let msg = transcript(
                &vault.audience,
                "vault-enroll",
                &[
                    &n,
                    id.as_bytes(),
                    identity.as_bytes(),
                    &root_key,
                    &recovery,
                    mode.label().as_bytes(),
                    &digest(&data),
                ],
            );
            let enrollment = json!({"challenge":hex::encode(n),"account_id":id,"identity_id":grant["identity_id"],"root_key":hex::encode(&root_key),"recovery_key":hex::encode(recovery),"data":hex::encode(&data),"grant":grant["grant"],"signature":sign(&root,"vault-enroll",&msg),"custody":mode});
            vault.request("POST", "/v1/entries", &enrollment, None, 201);
            vault.request("POST", "/v1/entries", &enrollment, None, 401);
            let n = vault.challenge("vault-recover");
            let recipient = derive_machine_keypair(
                &NeuralKey::generate().unwrap(),
                identity,
                device,
                1,
                Caps::ENCRYPT,
            )
            .unwrap();
            let pk = recipient.public_key();
            let msg = transcript(
                &vault.audience,
                "vault-recover",
                &[&n, id.as_bytes(), &pk.to_bytes()],
            );
            let mut request = json!({"challenge":hex::encode(n),"account_id":id,"recipient":hex::encode(pk.to_bytes()),"signature":sign(&root,"vault-recover",&msg)});
            vault.request("POST", "/v1/recover", &request, token, 401);
            request["signature"] = json!(sign(&guardian, "vault-recover", &msg));
            let envelope = vault.request("POST", "/v1/recover", &request, None, 200);
            vault.request("POST", "/v1/recover", &request, None, 401);
            let bundle = EncapBundle::from_bytes(&bytes(&envelope, "kem_bundle")).unwrap();
            let key = recipient
                .decapsulate(&bundle)
                .unwrap()
                .derive_key::<32>("vault-delivery", &pk, &bundle)
                .unwrap();
            let recovered = XChaCha20Poly1305::new((&*key).into())
                .decrypt(
                    XNonce::from_slice(&bytes(&envelope, "nonce")),
                    Payload {
                        msg: &bytes(&envelope, "ciphertext"),
                        aad: &msg,
                    },
                )
                .unwrap();
            let restored = match mode {
                Custody::EncryptedBackup => {
                    assert_eq!(recovered, data);
                    XChaCha20Poly1305::new((&backup_key).into())
                        .decrypt(XNonce::from_slice(&recovered[..24]), &recovered[24..])
                        .unwrap()
                }
                _ => recovered,
            };
            assert_eq!(restored, backup);
            replace_lost_device(&auth, id, &restored, token);
            let retired_login = device_login(&auth, id, device, &machine);
            auth.request("POST", "/v1/login", &retired_login, None, 401);
        }
        auth.request("POST", "/v1/logout", &Value::Null, token, 204);
        auth.request("GET", "/v1/me", &Value::Null, token, 401);
    }
}
