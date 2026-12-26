use super::super::lines::summary;

/// `git diff` as `lines::DIFF` asks for it, a rename written `old => new`.
fn diff(files: &[(&str, &str, &str)]) -> String {
    let paths = |path: &str| path.replace(" => ", "\0");
    let mut text = String::new();
    for (status, _, path) in files {
        text += &format!(":100644 100644 1a2b 3c4d {status}\0{}\0", paths(path));
    }
    for (_, lines, path) in files {
        let renamed = if path.contains(" => ") { "\0" } else { "" };
        text += &format!("{lines}\t{renamed}{}\0", paths(path));
    }
    text
}

#[test]
fn the_line_summary_counts_what_changed_and_not_what_moved() {
    let text = summary(&diff(&[
        (
            "R100",
            "0\t0",
            "crates/a/src/lib.rs => projects/be3/crates/a/src/lib.rs",
        ),
        (
            "R097",
            "3\t1",
            "crates/a/src/b.rs => projects/be3/crates/a/src/b.rs",
        ),
        ("D", "0\t1200", "crates/gone/src/lib.rs"),
        (
            "A",
            "10\t0",
            "projects/be3/crates/a/src/tests/a_row_fits.rs",
        ),
        ("M", "2\t2", "projects/be3/crates/a/src/tests.rs"),
        ("M", "-\t-", "projects/be3/crates/a/icons.ttf"),
        ("M", "500\t400", "Cargo.lock"),
    ]));
    assert_eq!(
        text,
        "| | Added | Removed | Net | Files |\n\
         | --- | ---: | ---: | ---: | ---: |\n\
         | **Code** | +3 | -1,201 | **-1,198** | 2 |\n\
         | New tests | +10 | -0 | **+10** | 1 |\n\
         | Existing tests | +2 | -2 | **0** | 1 |\n\n\
         1 file only moved.\n\n\
         <details><summary>Code by crate</summary>\n\n\
         | | Added | Removed | Net | Files |\n\
         | --- | ---: | ---: | ---: | ---: |\n\
         | `gone` | +0 | -1,200 | **-1,200** | 1 |\n\
         | `a` | +3 | -1 | **+2** | 1 |\n\n\
         </details>\n\n"
    );
    assert_eq!(summary(""), "None changed.\n\n");
}
