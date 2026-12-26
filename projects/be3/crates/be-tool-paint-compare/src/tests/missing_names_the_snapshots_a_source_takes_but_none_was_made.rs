use super::*;

#[test]
fn missing_names_the_snapshots_a_source_takes_but_none_was_made() {
    let directory = scratch("missing");
    put(&directory.join("made"), "made.paint", &painting("made"));
    put(&directory.join("accepted"), "kept.paint", &painting("kept"));
    put(
        &directory,
        "test.rs",
        br#"t.snapshot("made"); t.snapshot("kept"); t.snapshot("never"); t.snapshot(name);"#,
    );
    let mut options = options(&directory);
    options.sources = vec![directory.join("test.rs")];
    ran(&options);
    assert_eq!(
        std::fs::read_to_string(directory.join("out/missing")).unwrap(),
        "never.paint\n"
    );
}
