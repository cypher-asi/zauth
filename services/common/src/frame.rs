/// Every field (including the protocol tag) has an unsigned big-endian u32 byte length.
pub fn transcript(audience: &str, purpose: &str, fields: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for field in [
        b"zero-auth/v1".as_slice(),
        audience.as_bytes(),
        purpose.as_bytes(),
    ]
    .into_iter()
    .chain(fields.iter().copied())
    {
        out.extend_from_slice(
            &u32::try_from(field.len())
                .expect("bounded protocol field")
                .to_be_bytes(),
        );
        out.extend_from_slice(field);
    }
    out
}

pub fn receipt_message(
    issuer: &str,
    vault: &str,
    id: &[u8],
    root: &[u8],
    version: i64,
    challenge: &[u8],
    target: &str,
) -> Vec<u8> {
    transcript(
        issuer,
        "vault-erased",
        &[
            vault.as_bytes(),
            id,
            root,
            &version.to_be_bytes(),
            challenge,
            target.as_bytes(),
        ],
    )
}
