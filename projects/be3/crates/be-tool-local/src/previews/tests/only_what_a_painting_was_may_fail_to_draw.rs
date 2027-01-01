use super::*;

#[test]
fn only_what_a_painting_was_may_fail_to_draw() {
    let root = std::env::temp_dir().join(format!("be3-undrawable-previews-{}", std::process::id()));
    let (drawn, undrawn) = (root.join("drawn"), root.join("undrawn"));
    for directory in [&drawn, &undrawn] {
        fs::create_dir_all(directory).unwrap();
    }
    let native = Snapshot::of(
        beui_paint_snapshot::Frame {
            size: [2, 2],
            pixels_per_point: 1.0,
            background: [255, 0, 0, 255],
            primitives: Vec::new(),
        },
        Default::default(),
    );
    let browser = BrowserSnapshot::new([2, 2], "<html></html>");
    fs::write(drawn.join("sample.paint"), native.encode().unwrap()).unwrap();
    fs::write(undrawn.join("sample.paint"), browser.encode().unwrap()).unwrap();
    let output = root.join("output");

    let comment = generate(&undrawn, &drawn, &output, None, None).unwrap();
    assert!(comment.contains("1 changed, 0 added, 0 removed."));
    assert!(comment.contains("alt=\"After\""));
    assert!(!comment.contains("alt=\"Before\""));

    assert!(generate(&drawn, &undrawn, &output, None, None).is_err());
    fs::remove_dir_all(root).unwrap();
}
