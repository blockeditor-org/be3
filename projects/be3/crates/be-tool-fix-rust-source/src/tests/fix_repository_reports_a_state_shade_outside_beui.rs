use super::*;
use crate::fix_repository as fix;
use std::fs;

#[test]
fn fix_repository_reports_a_state_shade_outside_beui() {
    let root = temporary_directory();
    let text = r#"fn fill(hovered: bool) -> ColorRole {
    match hovered {
        true => ColorRole::Hover,
        false => ColorRole::Control,
    }
}

const LINK: TextColor = styled::TextColor::AccentHover;
"#;
    for name in ["widget", "beui-widget"] {
        let source = root.join("projects/be3/crates").join(name).join("src");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("lib.rs"), text).unwrap();
    }

    let error = fix(&root, true).unwrap_err().to_string();

    for line in [3, 8] {
        assert!(error.contains(&format!(
            "state shade outside beui: projects/be3/crates/widget/src/lib.rs:{line} "
        )));
    }
    assert!(!error.contains("beui-widget"));

    fs::remove_dir_all(root).unwrap();
}
