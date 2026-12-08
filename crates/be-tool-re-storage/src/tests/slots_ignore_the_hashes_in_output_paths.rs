use super::*;
use crate::slot::{mask, slot};

fn command(arguments: &[&str]) -> re::Command {
    re::Command {
        arguments: arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect(),
        ..Default::default()
    }
}

/// rustc's Command as buck2 sends it: its flags are in the `@` file, which carries the content hash of what it holds.
fn rustc(content: &str) -> re::Command {
    command(&[
        "buck-out/v2/art/root/buck/tools/__python3__/39f8032b1fdaef64/python3",
        "rustc_action.py",
        &format!(
            "@buck-out/v2/art/root/third-party/rust/__equivalent-1.0.2__/{content}/LPPR/equivalent-rlib-diag.args"
        ),
    ])
}

fn flags(configuration: &str, target: &str, dependency: &str) -> Vec<u8> {
    format!(
        "--crate-name=equivalent\n-Cmetadata=root//third-party/rust:equivalent-1.0.2#{configuration}\n--target={target}\n\
         --extern=dep=buck-out/v2/art/root/third-party/rust/__dep__/{dependency}/LPPR/libdep.rlib\n"
    )
    .into_bytes()
}

#[test]
fn slots_ignore_the_hashes_in_output_paths() {
    let linux = "af89a03dc539f4ac";
    let wasm = "f6932ebd69ce0d01";
    // Two commits' builds of one rlib: the content hashes differ, in the Command and in its flags.
    let first = slot(
        &rustc("fa11d9bbecd5f21a"),
        &[flags(linux, "x86_64-unknown-linux-gnu", "0123456789abcdef")],
    );
    let second = slot(
        &rustc("a45ec49f8a49f2b2"),
        &[flags(linux, "x86_64-unknown-linux-gnu", "fedcba9876543210")],
    );
    assert_eq!(first, second);
    // Another configuration of the same crate is another output, though its Command alone looks the same.
    let other = slot(
        &rustc("5b9e33126404e1ce"),
        &[flags(wasm, "wasm32-wasip1", "fedcba9876543210")],
    );
    assert_ne!(first, other);
    // A configuration's hash in a path is kept; only the one after a target's `__NAME__` goes.
    let out_dir = |configuration: &str| {
        command(&[&format!(
            "--out-dir=buck-out/v2/art/root/{configuration}/third-party/rust/__serde_core-1.0.228__/LPPF-depsfull"
        )])
    };
    assert_ne!(slot(&out_dir(linux), &[]), slot(&out_dir(wasm), &[]));
    assert_eq!(
        mask(
            "@buck-out/v2/art/root/third-party/rust/__equivalent-1.0.2__/fa11d9bbecd5f21a/LPPR/x.args"
        ),
        "@buck-out/v2/art/root/third-party/rust/__equivalent-1.0.2__/#/LPPR/x.args"
    );
    assert_eq!(
        mask("-Cmetadata=root//x:y#0123abcd4567ef89"),
        "-Cmetadata=root//x:y#0123abcd4567ef89"
    );
}
