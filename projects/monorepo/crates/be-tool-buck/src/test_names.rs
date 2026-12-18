//! The names of a Rust test's tests, for `./scripts/test NAME` to find which tests to run
//! (TestRunInfo's `names`, projects/monorepo/buck/dev/test.bzl):
//!
//! ```text
//! buck-tools test-names OUT FILE...
//! ```
//!
//! Each FILE is a source of the test, by its path from the root. For each function in a file
//! that holds a test attribute, OUT gets a line of the name libtest gives a test there: its
//! module path from the crate's src/ and the function, such as `media::tests::plays::plays`
//! for src/media/tests/plays.rs. A function that is no test is named too: a name only says
//! where to look, and the test's own filter decides what runs.

use std::process::ExitCode;

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let Some((out, files)) = arguments.split_first() else {
        return Err("usage: buck-tools test-names OUT FILE...".to_owned());
    };
    let mut names = std::collections::BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("could not read {file}: {error}"))?;
        if !text.contains("#[test") && !text.contains("#[tokio::test") {
            continue;
        }
        let Some(module) = module_of(file) else {
            continue;
        };
        for function in function_names(&text) {
            names.insert(match module.is_empty() {
                true => function.to_owned(),
                false => format!("{module}::{function}"),
            });
        }
    }
    let listed: String = names.into_iter().map(|name| name + "\n").collect();
    std::fs::write(out, listed).map_err(|error| format!("could not write {out}: {error}"))?;
    Ok(ExitCode::SUCCESS)
}

/// The module path of a file under a crate's src/, empty for its root; none for a file
/// elsewhere or a binary's.
pub fn module_of(file: &str) -> Option<String> {
    let file = file.replace('\\', "/");
    let at = file
        .find("src/")
        .filter(|at| *at == 0 || file[..*at].ends_with('/'))?;
    let relative = file[at + 4..].strip_suffix(".rs")?;
    if relative.starts_with("bin/") || relative == "main" {
        return None;
    }
    let relative = relative.strip_suffix("/mod").unwrap_or(relative);
    Some(match relative {
        "lib" | "mod" => String::new(),
        relative => relative.replace('/', "::"),
    })
}

fn function_names(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("fn ").filter_map(|(at, _)| {
        let rest = &text[at + 3..];
        let length = rest
            .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .unwrap_or(rest.len());
        (length > 0).then(|| &rest[..length])
    })
}
