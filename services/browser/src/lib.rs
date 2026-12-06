use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;
use zid::{
    IdentityId, IdentitySigningKey, MachineCertificate, MachineId, MachineKeyCapabilities as Caps,
    NeuralKey, SigningContext, derive_identity_signing_key, derive_machine_keypair,
};

#[path = "../../common/src/frame.rs"]
mod frame;
type Result<T> = std::result::Result<T, JsError>;
fn id(s: &str) -> Result<[u8; 16]> {
    Ok(*Uuid::parse_str(s)?.as_bytes())
}
fn seed(s: &[u8]) -> Result<NeuralKey> {
    Ok(NeuralKey::from_bytes(s.try_into()?))
}
fn challenge(s: &str) -> Result<[u8; 32]> {
    hex::decode(s)?
        .try_into()
        .map_err(|_| JsError::new("invalid challenge"))
}
fn custody(mode: &str) -> Result<()> {
    match mode {
        "self_custody" | "encrypted_backup" | "managed_recovery" => Ok(()),
        _ => Err(JsError::new("invalid custody mode")),
    }
}
fn sig(root: &IdentitySigningKey, purpose: &str, msg: &[u8]) -> Result<String> {
    Ok(hex::encode(
        root.sign(&SigningContext::identity(purpose)?, msg)?
            .to_bytes(),
    ))
}

#[wasm_bindgen]
pub struct Device {
    identity: IdentityId,
    machine: MachineId,
    key: zid::MachineKeyPair,
}
#[wasm_bindgen]
impl Device {
    #[wasm_bindgen(constructor)]
    pub fn new(device_seed: &[u8], identity_id: &str, device_id: &str) -> Result<Device> {
        let identity = IdentityId::new(id(identity_id)?);
        let machine = MachineId::new(id(device_id)?);
        Ok(Self {
            identity,
            machine,
            key: derive_machine_keypair(
                &seed(device_seed)?,
                identity,
                machine,
                0,
                Caps::FULL_DEVICE,
            )?,
        })
    }
    pub fn enroll(&self, root_seed: &[u8], audience: &str, n: &str, mode: &str) -> Result<String> {
        custody(mode)?;
        let root = derive_identity_signing_key(&seed(root_seed)?, self.identity)?;
        let public = self.key.public_key();
        let cert = MachineCertificate::issue(
            &root,
            self.identity,
            &public,
            self.machine,
            0,
            Caps::FULL_DEVICE,
        )?
        .to_bytes();
        let key = root.verifying_key().to_bytes();
        let msg = frame::transcript(
            audience,
            "enroll",
            &[
                &challenge(n)?,
                &key,
                &public.to_bytes(),
                &cert,
                mode.as_bytes(),
            ],
        );
        Ok(json!({"root_key":hex::encode(key),"machine_key":hex::encode(public.to_bytes()),"certificate":hex::encode(cert),"challenge":n,"custody":mode,"signature":sig(&root,"enroll",&msg)?}).to_string())
    }
    pub fn login(&self, audience: &str, n: &str, account: &str) -> Result<String> {
        let msg = frame::transcript(
            audience,
            "login",
            &[&challenge(n)?, &id(account)?, self.machine.as_bytes()],
        );
        Ok(json!({"account_id":account,"device_id":Uuid::from_bytes(*self.machine.as_bytes()).to_string(),"challenge":n,"signature":hex::encode(self.key.sign(&SigningContext::machine("login")?,&msg)?.to_bytes())}).to_string())
    }
    pub fn email_proof(
        &self,
        audience: &str,
        n: &str,
        account: &str,
        purpose: &str,
        binding: &str,
    ) -> Result<String> {
        if !matches!(purpose, "email-start" | "email-finish") {
            return Err(JsError::new("Unknown email action"));
        }
        let msg = frame::transcript(
            audience,
            purpose,
            &[
                &challenge(n)?,
                &id(account)?,
                self.machine.as_bytes(),
                binding.as_bytes(),
            ],
        );
        Ok(json!({"account_id":account,"device_id":Uuid::from_bytes(*self.machine.as_bytes()).to_string(),"challenge":n,"signature":hex::encode(self.key.sign(&SigningContext::machine(purpose)?,&msg)?.to_bytes())}).to_string())
    }
    pub fn replace(
        &self,
        root_seed: &[u8],
        audience: &str,
        n: &str,
        account: &str,
    ) -> Result<String> {
        let root = derive_identity_signing_key(&seed(root_seed)?, self.identity)?;
        let pk = self.key.public_key();
        let cert = MachineCertificate::issue(
            &root,
            self.identity,
            &pk,
            self.machine,
            0,
            Caps::FULL_DEVICE,
        )?
        .to_bytes();
        let msg = frame::transcript(
            audience,
            "replace-device",
            &[&challenge(n)?, &id(account)?, &pk.to_bytes(), &cert],
        );
        Ok(json!({"account_id":account,"machine_key":hex::encode(pk.to_bytes()),"certificate":hex::encode(cert),"challenge":n,"signature":sig(&root,"replace-device",&msg)?}).to_string())
    }
    pub fn recovery_request(
        &self,
        guardian: &[u8],
        audience: &str,
        n: &str,
        account: &str,
    ) -> Result<String> {
        let pk = self.key.public_key().to_bytes();
        let msg = frame::transcript(
            audience,
            "vault-recover",
            &[&challenge(n)?, &id(account)?, &pk],
        );
        Ok(json!({"account_id":account,"recipient":hex::encode(pk),"challenge":n,"signature":sig(&IdentitySigningKey::from_seed(guardian.try_into()?),"vault-recover",&msg)?}).to_string())
    }
    pub fn open_delivery(
        &self,
        audience: &str,
        n: &str,
        account: &str,
        response: &str,
    ) -> Result<Vec<u8>> {
        let v: serde_json::Value = serde_json::from_str(response)?;
        let field = |s: &str| -> Result<Vec<u8>> {
            Ok(hex::decode(
                v[s].as_str()
                    .ok_or(JsError::new("missing envelope field"))?,
            )?)
        };
        let pk = self.key.public_key();
        let bundle = zid::EncapBundle::from_bytes(&field("kem_bundle")?)?;
        let shared =
            self.key
                .decapsulate(&bundle)?
                .derive_key::<32>("vault-delivery", &pk, &bundle)?;
        let msg = frame::transcript(
            audience,
            "vault-recover",
            &[&challenge(n)?, &id(account)?, &pk.to_bytes()],
        );
        let iv: [u8; 24] = field("nonce")?
            .try_into()
            .map_err(|_| JsError::new("invalid nonce"))?;
        XChaCha20Poly1305::new((&*shared).into())
            .decrypt(
                (&iv).into(),
                chacha20poly1305::aead::Payload {
                    msg: &field("ciphertext")?,
                    aad: &msg,
                },
            )
            .map_err(|_| JsError::new("invalid recovery envelope"))
    }
}
#[wasm_bindgen]
pub fn backup_payload(root_seed: &[u8], identity: &str, backup_key: &[u8]) -> Result<Vec<u8>> {
    let mut data = Zeroizing::new(Vec::with_capacity(48));
    data.extend_from_slice(&id(identity)?);
    data.extend_from_slice(seed(root_seed)?.as_bytes());
    let mut iv = [0; 24];
    getrandom::fill(&mut iv).map_err(|_| JsError::new("random source unavailable"))?;
    let cipher =
        XChaCha20Poly1305::new_from_slice(backup_key).map_err(|_| JsError::new("invalid key"))?;
    let ct = cipher
        .encrypt((&iv).into(), data.as_slice())
        .map_err(|_| JsError::new("cannot wrap backup"))?;
    Ok([iv.as_slice(), &ct].concat())
}
#[wasm_bindgen]
pub fn open_backup(data: &[u8], backup_key: &[u8]) -> Result<Vec<u8>> {
    if data.len() != 88 {
        return Err(JsError::new("invalid backup"));
    }
    XChaCha20Poly1305::new_from_slice(backup_key)
        .map_err(|_| JsError::new("invalid key"))?
        .decrypt(XNonce::from_slice(&data[..24]), &data[24..])
        .map_err(|_| JsError::new("cannot unlock backup"))
}
#[wasm_bindgen]
pub struct VaultEnrollment {
    root: IdentitySigningKey,
    guardian: Vec<u8>,
    identity: [u8; 16],
}
#[wasm_bindgen]
impl VaultEnrollment {
    #[wasm_bindgen(constructor)]
    pub fn new(root_seed: &[u8], identity: &str, guardian_seed: &[u8]) -> Result<VaultEnrollment> {
        let identity = id(identity)?;
        Ok(Self {
            root: derive_identity_signing_key(&seed(root_seed)?, IdentityId::new(identity))?,
            guardian: IdentitySigningKey::from_seed(guardian_seed.try_into()?)
                .verifying_key()
                .to_bytes(),
            identity,
        })
    }
    pub fn request(
        &self,
        audience: &str,
        n: &str,
        account: &str,
        mode: &str,
        data: &[u8],
        grant: &str,
    ) -> Result<String> {
        custody(mode)?;
        let key = self.root.verifying_key().to_bytes();
        let msg = frame::transcript(
            audience,
            "vault-enroll",
            &[
                &challenge(n)?,
                &id(account)?,
                &self.identity,
                &key,
                &self.guardian,
                mode.as_bytes(),
                &Sha256::digest(data),
            ],
        );
        Ok(json!({"account_id":account,"identity_id":Uuid::from_bytes(self.identity).to_string(),"root_key":hex::encode(key),"recovery_key":hex::encode(&self.guardian),"data":hex::encode(data),"grant":grant,"custody":mode,"challenge":n,"signature":sig(&self.root,"vault-enroll",&msg)?}).to_string())
    }
}
#[wasm_bindgen]
pub fn verify_jws(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    use ml_dsa::{MlDsa87, Signature, VerifyingKey};
    let Ok(key) = key.try_into() else {
        return false;
    };
    let Ok(sig) = Signature::<MlDsa87>::try_from(signature) else {
        return false;
    };
    VerifyingKey::<MlDsa87>::decode(&key).verify_with_context(message, b"", &sig)
}

#[wasm_bindgen]
pub struct AccountPolicy {
    key: IdentitySigningKey,
    account: [u8; 16],
    issuer: String,
    vault: String,
    generation: i64,
}
#[wasm_bindgen]
impl AccountPolicy {
    #[wasm_bindgen(constructor)]
    pub fn new(
        root_seed: &[u8],
        identity: &str,
        account: &str,
        issuer: &str,
        vault: &str,
        generation: i64,
    ) -> Result<AccountPolicy> {
        let key = derive_identity_signing_key(&seed(root_seed)?, IdentityId::new(id(identity)?))?;
        Ok(Self {
            key,
            account: id(account)?,
            issuer: issuer.into(),
            vault: vault.into(),
            generation,
        })
    }
    pub fn change(&self, target: &str, n: &str, receipt: Option<String>) -> Result<String> {
        let msg = frame::transcript(
            &self.issuer,
            "account-policy",
            &[
                &challenge(n)?,
                &self.account,
                target.as_bytes(),
                &self.generation.to_be_bytes(),
            ],
        );
        Ok(json!({"account_id":Uuid::from_bytes(self.account).to_string(),"target":target,"challenge":n,"signature":sig(&self.key,"account-policy",&msg)?,"receipt":receipt}).to_string())
    }
    pub fn forget(
        &self,
        prior: &str,
        target: &str,
        grant: &str,
        auth_nonce: &str,
        vault_nonce: &str,
    ) -> Result<String> {
        let root = self.key.verifying_key().to_bytes();
        let receipt = frame::receipt_message(
            &self.issuer,
            &self.vault,
            &self.account,
            &root,
            self.generation,
            &challenge(auth_nonce)?,
            target,
        );
        let msg = frame::transcript(
            &self.vault,
            "vault-forget",
            &[&challenge(vault_nonce)?, &receipt],
        );
        Ok(json!({"account_id":Uuid::from_bytes(self.account).to_string(),"root_key":hex::encode(root),"custody":prior,"target":target,"grant":grant,"challenge":vault_nonce,"auth_challenge":auth_nonce,"signature":sig(&self.key,"vault-forget",&msg)?}).to_string())
    }
}
