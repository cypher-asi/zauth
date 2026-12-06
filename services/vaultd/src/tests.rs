use super::*;
use zid::{
    IdentitySigningKey, MachineId, MachineKeyCapabilities, SigningContext, derive_machine_keypair,
};

#[test]
fn grant_is_scoped_to_issuer_vault_owner_account_and_mode() {
    let signer = IdentitySigningKey::from_seed(&[3; 32]);
    let key = signer.verifying_key();
    let msg = grant_message("vault", "auth", b"id", b"root", Custody::EncryptedBackup);
    let sig = hex::encode(
        signer
            .sign(&SigningContext::identity("custody-grant").unwrap(), &msg)
            .unwrap()
            .to_bytes(),
    );
    assert!(verify_root(&key, "custody-grant", &msg, &sig).is_ok());
    for forged in [
        grant_message("vault2", "auth", b"id", b"root", Custody::EncryptedBackup),
        grant_message("vault", "auth2", b"id", b"root", Custody::EncryptedBackup),
        grant_message("vault", "auth", b"id2", b"root", Custody::EncryptedBackup),
        grant_message("vault", "auth", b"id", b"root2", Custody::EncryptedBackup),
        grant_message("vault", "auth", b"id", b"root", Custody::ManagedRecovery),
    ] {
        assert!(verify_root(&key, "custody-grant", &forged, &sig).is_err());
    }
}
#[test]
fn stored_ciphertext_cannot_be_rebound_to_a_new_guardian() {
    let key = random32().unwrap();
    let id = Uuid::new_v4();
    let aad = stored_aad("vault", &id, b"owner", b"guardian");
    let (nonce, ciphertext) = seal(&key, &aad, b"root material").unwrap();
    let cipher = XChaCha20Poly1305::new((&key).into());
    let open = |aad: &[u8]| {
        cipher.decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad,
            },
        )
    };
    assert_eq!(open(&aad).unwrap(), b"root material");
    assert!(open(&stored_aad("vault", &id, b"owner", b"other")).is_err());
}
#[test]
fn only_selected_recipient_opens_recovery_delivery() {
    let machine = || {
        derive_machine_keypair(
            &NeuralKey::generate().unwrap(),
            IdentityId::new([1; 16]),
            MachineId::new([2; 16]),
            0,
            MachineKeyCapabilities::ENCRYPT,
        )
        .unwrap()
    };
    let recipient = machine();
    let other = machine();
    let target = recipient.public_key();
    let (secret, bundle) = target.encapsulate().unwrap();
    let key = secret
        .derive_key::<32>("vault-delivery", &target, &bundle)
        .unwrap();
    let (nonce, ciphertext) = seal(&key, b"proof", b"backup").unwrap();
    let open = |device: &zid::MachineKeyPair| {
        let shared = device.decapsulate(&bundle).unwrap();
        let key = shared
            .derive_key::<32>("vault-delivery", &device.public_key(), &bundle)
            .unwrap();
        XChaCha20Poly1305::new((&*key).into()).decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: b"proof",
            },
        )
    };
    assert_eq!(open(&recipient).unwrap(), b"backup");
    assert!(open(&other).is_err());
}
