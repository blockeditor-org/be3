use super::*;

/// The secrets the server derives from its own (the S3 endpoint's keys) are HKDF-SHA256 of it,
/// one purpose each, as every other key derivation in be3 is.
#[tokio::test]
async fn a_secret_derived_from_the_servers_own_is_hkdf_of_it() {
    let harness = Harness::start().await;
    harness.member("ada@example.com").await;
    let database = metadata_database(&harness.directory);
    database
        .execute("UPDATE server_account SET secret = ?1", [&[7u8; 32][..]])
        .unwrap();
    let key = crate::organization::ServerKey::load_or_create(&database).unwrap();
    // Worked out by another HKDF.
    for (purpose, expected) in [
        (
            "s3 access key",
            "680aaacb95cc171f87b16e697c446228d3ae6ff779ac429b90feb42b91b5110b",
        ),
        (
            "s3 secret key",
            "b3b64850f42b2c7f96c62ad5620ea6ffb101d0518dc962d0756e2e6acb711d3f",
        ),
    ] {
        assert_eq!(hex::encode(key.derived(purpose)), expected, "{purpose}");
    }
}
