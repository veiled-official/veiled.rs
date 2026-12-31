use ed25519_dalek::{Signature, VerifyingKey};

pub fn verify_interaction_signature(
    public_key_hex: &str,
    signature_hex: &str,
    timestamp: &str,
    body: &[u8],
) -> bool {
    let Ok(pk_bytes) = hex::decode(public_key_hex) else {
        return false;
    };
    let Ok(pk_array): Result<[u8; 32], _> = pk_bytes.try_into() else {
        return false;
    };
    let Ok(verifying_key) = VerifyingKey::from_bytes(&pk_array) else {
        return false;
    };

    let Ok(sig_bytes) = hex::decode(signature_hex) else {
        return false;
    };
    let Ok(sig_array): Result<[u8; 64], _> = sig_bytes.try_into() else {
        return false;
    };
    let signature = Signature::from_bytes(&sig_array);

    let mut message = Vec::with_capacity(timestamp.len() + body.len());
    message.extend_from_slice(timestamp.as_bytes());
    message.extend_from_slice(body);

    verifying_key.verify_strict(&message, &signature).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn verifies_valid_and_rejects_tampered_interaction_signature() {
        let secret = [7u8; 32];
        let signing_key = SigningKey::from_bytes(&secret);
        let public_key_hex = hex::encode(signing_key.verifying_key().as_bytes());

        let timestamp = "1735689600";
        let body = br#"{"type":1}"#;
        let mut msg = Vec::new();
        msg.extend_from_slice(timestamp.as_bytes());
        msg.extend_from_slice(body);

        let sig = signing_key.sign(&msg);
        let sig_hex = hex::encode(sig.to_bytes());

        assert!(verify_interaction_signature(
            &public_key_hex,
            &sig_hex,
            timestamp,
            body
        ));
        assert!(!verify_interaction_signature(
            &public_key_hex,
            &sig_hex,
            timestamp,
            br#"{"type":2}"#
        ));
        assert!(!verify_interaction_signature(
            "not-hex", &sig_hex, timestamp, body
        ));
    }
}
