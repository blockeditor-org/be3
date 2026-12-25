use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

/// What git is asked for: each file that changed with its status and its lines, one that moved
/// as one file however many moved.
pub const DIFF: [&str; 6] = ["diff", "--raw", "--numstat", "-z", "-M", "-l100000"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Code,
    NewTests,
    Tests,
    Build,
    Docs,
    Other,
}

const CODE: [&str; 10] = [
    "rs", "js", "mjs", "java", "go", "wgsl", "wit", "wat", "css", "html",
];

const BUILD_DIRECTORIES: [&str; 5] = [
    "buck",
    "scripts",
    "crates/be-tool-local",
    "crates/be-tool-fix-rust-source",
    ".github",
];

const BUILD_FILES: [&str; 4] = [
    ".cargo/config.toml",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "clippy.toml",
];

const MOST_CRATES: usize = 10;

/// What a line of the file at `path` counts as, or `None` for what no person writes: paintings,
/// lock files and the facts ./scripts/buckify generates.
pub fn kind(path: &str) -> Option<Kind> {
    let (project, rest) = path
        .strip_prefix("projects/")
        .and_then(|path| path.split_once('/'))
        .unwrap_or(("", path));
    let name = path.rsplit('/').next().unwrap_or(path);
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let in_crate = rest.starts_with("crates/");
    if ["paint", "lock"].contains(&extension)
        || ["lock.sha256", "package-lock.json", "dependencies.lock.json"].contains(&name)
        || (name == "PACKAGE" && in_crate)
    {
        return None;
    }
    if extension == "md" {
        return Some(Kind::Docs);
    }
    let under = |directory: &str| {
        rest.strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    if name == "tests.rs"
        || under("compile_fail")
        || under("crates/be-host-tests")
        || rest
            .split('/')
            .any(|part| ["tests", "web-test"].contains(&part))
    {
        return Some(Kind::Tests);
    }
    if project == "monorepo"
        || BUILD_DIRECTORIES.iter().any(|directory| under(directory))
        || BUILD_FILES.contains(&rest)
        || ["BUCK", "BUCK.v2", "PACKAGE", "Cargo.toml", ".buckconfig"].contains(&name)
        || ["bzl", "bxl", "sh"].contains(&extension)
    {
        return Some(Kind::Build);
    }
    if CODE.contains(&extension) {
        return Some(Kind::Code);
    }
    Some(Kind::Other)
}

#[derive(Clone, Copy, Default)]
struct Total {
    added: u64,
    removed: u64,
    files: u64,
}

impl Total {
    fn count(&mut self, added: u64, removed: u64) {
        self.added += added;
        self.removed += removed;
        self.files += 1;
    }

    fn row(&self, label: &str) -> String {
        let net = self.added as i64 - self.removed as i64;
        let sign = match net {
            0 => "",
            1.. => "+",
            _ => "-",
        };
        format!(
            "| {label} | +{} | -{} | **{sign}{}** | {} |\n",
            grouped(self.added),
            grouped(self.removed),
            grouped(net.unsigned_abs()),
            grouped(self.files)
        )
    }
}

fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The comment's section on what `git diff` printed, asked for as [`DIFF`] has it.
pub fn summary(diff: &str) -> String {
    let mut kinds: BTreeMap<Kind, Total> = BTreeMap::new();
    let mut crates: BTreeMap<&str, Total> = BTreeMap::new();
    let mut new = HashSet::new();
    let mut moved = 0;
    let mut fields = diff.split('\0');
    while let Some(field) = fields.next() {
        if let Some(status) = field.strip_prefix(':') {
            let status = status.rsplit(' ').next().unwrap_or_default();
            let path = fields.next().unwrap_or_default();
            if status == "A" {
                new.insert(path);
            } else if status.starts_with('R') {
                fields.next();
            }
            continue;
        }
        let mut counts = field.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) =
            (counts.next(), counts.next(), counts.next())
        else {
            continue;
        };
        let renamed = path.is_empty();
        let path = if renamed {
            fields.next();
            fields.next().unwrap_or_default()
        } else {
            path
        };
        let (Ok(added), Ok(removed)) = (added.parse(), removed.parse()) else {
            continue;
        };
        if (added, removed) == (0, 0) {
            moved += u64::from(renamed);
            continue;
        }
        let Some(kind) = kind(path) else {
            continue;
        };
        let kind = match kind {
            Kind::Tests if new.contains(path) => Kind::NewTests,
            kind => kind,
        };
        kinds.entry(kind).or_default().count(added, removed);
        if kind == Kind::Code {
            crates.entry(place(path)).or_default().count(added, removed);
        }
    }

    let mut text = String::new();
    if kinds.is_empty() {
        text.push_str("None changed.\n\n");
    } else {
        text.push_str("| | Added | Removed | Net | Files |\n| --- | ---: | ---: | ---: | ---: |\n");
        for (kind, total) in &kinds {
            text.push_str(&total.row(match kind {
                Kind::Code => "**Code**",
                Kind::NewTests => "New tests",
                Kind::Tests => "Existing tests",
                Kind::Build => "Build and tooling",
                Kind::Docs => "Docs",
                Kind::Other => "Other files",
            }));
        }
        text.push('\n');
    }
    match moved {
        0 => {}
        1 => text.push_str("1 file only moved.\n\n"),
        _ => {
            let _ = writeln!(text, "{} files only moved.\n", grouped(moved));
        }
    }
    if crates.len() > 1 {
        let mut crates: Vec<_> = crates.into_iter().collect();
        crates.sort_by_key(|(_, total)| std::cmp::Reverse(total.added + total.removed));
        let label = match crates.len() {
            ..=MOST_CRATES => "Code by crate".to_owned(),
            all => format!(
                "Code by crate: the {MOST_CRATES} that changed most, of {}",
                grouped(all as u64)
            ),
        };
        let _ = write!(
            text,
            "<details><summary>{label}</summary>\n\n| | Added | Removed | Net | Files |\n| --- | ---: | ---: | ---: | ---: |\n"
        );
        for (name, total) in crates.iter().take(MOST_CRATES) {
            text.push_str(&total.row(&format!("`{name}`")));
        }
        text.push_str("\n</details>\n\n");
    }
    text
}

/// The crate the file at `path` is in, or the directory for one in none.
fn place(path: &str) -> &str {
    let after = match path.strip_prefix("crates/") {
        Some(after) => after,
        None => match path.split_once("/crates/") {
            Some((_, after)) => after,
            None => {
                return path
                    .rsplit_once('/')
                    .map_or(path, |(directory, _)| directory);
            }
        },
    };
    after.split('/').next().unwrap_or(after)
}
