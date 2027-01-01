use crate::looks_like_row;

#[test]
fn a_rows_id_is_told_from_a_name() {
    for id in ["BE-7K3Q2M", " be-abcdef ", "P1-000000"] {
        assert!(looks_like_row(id), "{id}");
    }
    for name in [
        "Issues",
        "BE-7K3Q2",
        "-7K3Q2M",
        "12-345678",
        "to-do-things",
        "a b-7K3Q2M",
    ] {
        assert!(!looks_like_row(name), "{name}");
    }
}
