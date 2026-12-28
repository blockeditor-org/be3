use super::*;

/// `identities.credential` is webauthn-rs's own form, so an update of it could leave every passkey
/// stored before it no way in. Never record this again: read what it holds instead.
const STORED: &str = r#"{
    "cred": {
        "cred_id": "sjivd9tVRZO5DtJ4LDma9w",
        "cred": {
            "type_": "ES256",
            "key": {
                "EC_EC2": {
                    "curve": "SECP256R1",
                    "x": "0gFQRGqXVRmZwWUMeKox6E73ZZV4AxcRw3W4Fz3vJN4",
                    "y": "foIEOPqzqtJDlElsBZrrCaJbVQn548JC2Z4xy8O-yiU"
                }
            }
        },
        "counter": 1,
        "transports": null,
        "user_verified": true,
        "backup_eligible": false,
        "backup_state": false,
        "registration_policy": "required",
        "extensions": {
            "cred_protect": "Ignored",
            "hmac_create_secret": "NotRequested",
            "appid": "NotRequested",
            "cred_props": "Ignored"
        },
        "attestation": {
            "data": "None",
            "metadata": "None"
        },
        "attestation_format": "none"
    }
}"#;

#[test]
fn a_passkey_stored_by_an_earlier_version_still_reads() {
    let passkey = read(STORED).unwrap();
    assert_eq!(
        subject("be.test", passkey.cred_id()),
        "be.test sjivd9tVRZO5DtJ4LDma9w"
    );
    // Where `note_use` finds the counter, in what is stored after a sign-in.
    let kept: serde_json::Value = serde_json::from_str(&stored(&passkey).unwrap()).unwrap();
    assert_eq!(kept["cred"]["counter"], 1);
}
