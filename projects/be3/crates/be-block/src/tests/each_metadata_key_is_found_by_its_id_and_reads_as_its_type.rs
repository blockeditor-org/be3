/// An id is never another key's, nor its value of another type, once a build has written it.
#[test]
fn each_metadata_key_is_found_by_its_id_and_reads_as_its_type() {
    let recorded = [
        "70726566-6978-6573-2d6b-696e642d3031 Defined reference",
        "74616773-2d6b-696e-642d-626533643031 Defined reference",
        "6be36d65-7461-5400-8a1e-746167730001 Defined [reference]",
        "6be36d65-7461-5400-8a1e-746167630001 Derived be_block::workspace_settings::TagColor",
        "6be36d65-7461-4500-8a1e-656469740001 Defined uuid",
    ];
    assert_eq!(crate::workspace_settings::recorded_keys(), recorded);
}
