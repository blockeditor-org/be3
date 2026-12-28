/// An id is never another key's, nor its value of another type, once a build has written it.
#[test]
fn each_metadata_key_is_found_by_its_id_and_reads_as_its_type() {
    let recorded = [
        "6be36d65-7461-4e00-8a1e-6e616d650001 Defined text",
        "6be36d65-7461-4900-8a1e-69636f6e0002 Defined text",
        "6be36d65-7461-4900-8a1e-636f6c720001 Defined [u8; 3]",
        "6be36d65-7461-4e00-8a1e-6e616d650002 Derived text",
        "6be36d65-7461-5400-8a1e-7468756d0001 Derived be_block_content::metadata::Thumbhash",
        "6be36d65-7461-5000-8a1e-707265660001 Derived text",
        "6be36d65-7461-4100-8a1e-617274690001 Defined be_block_content::metadata::Artifact",
        "6be36d65-7461-4100-8a1e-6d6164650001 Defined u64",
        "6be36d65-7461-4c00-8a1e-6c6f63610001 Defined uuid",
        "6be36d65-7461-4d00-8a1e-6d7966690001 Defined bool",
        "6be36d65-7461-5800-8a1e-657865630001 Defined bool",
        "6be36d65-7461-4400-8a1e-64656c660001 Defined be_block_content::metadata::DeletedFrom",
        "6be36d65-7461-5300-8a1e-736574740001 Defined reference",
        "6be36d65-7461-4900-8a1e-736561720001 Defined reference",
        "6be36d65-7461-5400-8a1e-7468756d0002 Defined reference",
        "6be36d65-7461-4300-8a1e-637262790001 Defined text",
        "6be36d65-7461-5600-8a1e-766965770001 Defined uuid",
    ];
    assert_eq!(crate::metadata::recorded_keys(), recorded);
}
