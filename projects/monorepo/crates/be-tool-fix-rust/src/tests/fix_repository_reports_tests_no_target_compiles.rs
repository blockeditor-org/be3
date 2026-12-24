use super::*;
use crate::{Rules, TestTargets};
use std::fs;

/// Crates whose tests run as a guest too are named `guest`.
struct Guests;

impl Rules for Guests {
    fn test_targets(&self, crate_name: &str) -> TestTargets {
        match crate_name {
            "guest" => TestTargets {
                wasm: true,
                cfgs: &["custom"],
            },
            _ => TestTargets::default(),
        }
    }
}

#[test]
fn fix_repository_reports_tests_no_target_compiles() {
    let root = temporary_directory();
    let gates = [
        ("custom", false),
        ("any(custom, test)", true),
        ("any(not(target_arch = \"wasm32\"), custom)", true),
        ("not(custom)", true),
        ("all(unix, not(custom))", true),
        ("all(test, custom)", false),
        ("target_arch = \"wasm32\"", false),
        ("windows", false),
        ("target_os = \"linux\"", true),
        ("any(target_os = \"macos\", target_os = \"windows\")", false),
        ("feature = \"extra\"", true),
    ];
    for name in ["native", "guest"] {
        let source = root.join("crates").join(name).join("src");
        let mut library = String::new();
        for (at, (gate, _)) in gates.iter().enumerate() {
            library.push_str(&format!("#[cfg({gate})]\nmod part{at};\n"));
            let part = source.join(format!("part{at}"));
            fs::create_dir_all(part.join("inner/tests")).unwrap();
            let file = |path: &str, text: &str| fs::write(part.join(path), text).unwrap();
            file("inner.rs", "#[cfg(test)]\nmod tests;\n");
            file("inner/tests.rs", "mod works;\n");
            file("inner/tests/works.rs", "#[test]\nfn works() {}\n");
            fs::write(part.with_extension("rs"), "mod inner;\n").unwrap();
        }
        fs::write(source.join("lib.rs"), library).unwrap();
    }

    let error = crate::fix_repository(&root, true, &Guests)
        .unwrap_err()
        .to_string();

    for (at, (gate, runs)) in gates.iter().enumerate() {
        let reported = |name: &str| {
            error.contains(&format!(
                "tests that never run: crates/{name}/src/part{at}/inner/tests are"
            ))
        };
        assert_eq!(reported("native"), !runs, "{gate}: {error}");
        assert!(!reported("guest"), "{gate}: {error}");
    }

    fs::remove_dir_all(root).unwrap();
}
