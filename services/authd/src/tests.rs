use super::*;
use zid::{IdentityId, MachineId, NeuralKey, derive_identity_signing_key, derive_machine_keypair};

fn enrollment(caps: MachineKeyCapabilities) -> Enrollment {
    let seed = NeuralKey::generate().unwrap();
    let id = IdentityId::new(*Uuid::new_v4().as_bytes());
    let device_id = MachineId::new(*Uuid::new_v4().as_bytes());
    let root = derive_identity_signing_key(&seed, id).unwrap();
    let device = derive_machine_keypair(&seed, id, device_id, 0, caps)
        .unwrap()
        .public_key();
    let cert = MachineCertificate::issue(&root, id, &device, device_id, 0, caps)
        .unwrap()
        .to_bytes();
    let root_key = root.verifying_key().to_bytes();
    let machine = device.to_bytes();
    let msg = transcript(
        "auth",
        "enroll",
        &[&[7; 32], &root_key, &machine, &cert, b"self_custody"],
    );
    Enrollment {
        root_key: hex::encode(root_key),
        machine_key: hex::encode(machine),
        certificate: hex::encode(cert),
        custody: Custody::SelfCustody,
        challenge: hex::encode([7; 32]),
        signature: hex::encode(
            root.sign(&SigningContext::identity("enroll").unwrap(), &msg)
                .unwrap()
                .to_bytes(),
        ),
    }
}
#[test]
fn enrollment_binds_challenge_audience_and_custody() {
    let mut e = enrollment(MachineKeyCapabilities::FULL_DEVICE);
    assert!(verify_enrollment("auth", &e, &[7; 32]).is_ok());
    assert!(verify_enrollment("other", &e, &[7; 32]).is_err());
    assert!(verify_enrollment("auth", &e, &[8; 32]).is_err());
    e.custody = Custody::ManagedRecovery;
    assert!(verify_enrollment("auth", &e, &[7; 32]).is_err());
}
#[test]
fn device_certificate_requires_authentication_capability() {
    let e = enrollment(MachineKeyCapabilities::SIGN);
    assert!(verify_enrollment("auth", &e, &[7; 32]).is_err());
}
#[test]
fn rejects_substituted_certificate_key_and_legacy_wire_key() {
    let mut e = enrollment(MachineKeyCapabilities::FULL_DEVICE);
    e.machine_key = enrollment(MachineKeyCapabilities::FULL_DEVICE).machine_key;
    assert!(verify_enrollment("auth", &e, &[7; 32]).is_err());
    e.machine_key = hex::encode([0; 32]);
    assert!(verify_enrollment("auth", &e, &[7; 32]).is_err());
}
