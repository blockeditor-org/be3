//! Tests no test target of their crate builds: under a module whose `cfg` is never true there, they
//! are compiled out, and nothing says they did not run.

use super::*;

/// What a crate's test targets are built for, which each `cfg` they set is known by.
#[derive(Clone, Copy, Debug, Default)]
pub struct TestTargets {
    /// They run as wasm too, not only on Linux.
    pub wasm: bool,
    /// The crate's own cfgs (`check-cfg` in Cargo.toml) one of them sets.
    pub cfgs: &'static [&'static str],
}

/// The modules under `src/` that hold tests in the `tests_directory` and are never compiled for
/// `targets`, each a violation.
pub(crate) fn unrun_tests(
    root: &Path,
    tests_directory: &Path,
    targets: TestTargets,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut violations = Vec::new();
    let mut directory = tests_directory.to_path_buf();
    while let Some((declaring, module)) = declaring_file(&directory) {
        let source = fs::read(&declaring)?;
        let tree = parse(&source)?;
        for module in modules(tree.syntax(), &module) {
            let never = module.attrs().find(|attribute| {
                let text = attribute.syntax().text().to_string();
                condition(&text).is_some_and(|cfg| !Cfg::parse(cfg).may_be(true, targets))
            });
            if let Some(attribute) = never {
                violations.push(format!(
                    "tests that never run: {} are compiled out, as no test target of the crate is `{}` ({})",
                    relative(root, tests_directory),
                    attribute.syntax().text(),
                    relative(root, &declaring),
                ));
            }
        }
        let Some(parent) = directory.parent() else {
            break;
        };
        directory = parent.to_path_buf();
    }
    Ok(violations)
}

/// The file that declares the module whose directory is `directory`, and the module's name:
/// none for a crate's `src/`.
fn declaring_file(directory: &Path) -> Option<(PathBuf, String)> {
    let module = directory.file_name()?.to_str()?.to_owned();
    let parent = directory.parent()?;
    if module == "src" {
        return None;
    }
    let main = module == "main_tests";
    let candidates = [
        parent.with_extension("rs"),
        parent.join("lib.rs"),
        parent.join("main.rs"),
    ];
    let declaring = candidates
        .into_iter()
        .filter(|path| !main || path.ends_with("main.rs"))
        .find(|path| path.is_file())?;
    Some((declaring, module))
}

fn modules(node: &SyntaxNode, name: &str) -> Vec<ast::Module> {
    node.children()
        .filter_map(ast::Module::cast)
        .filter(|module| module.name().is_some_and(|named| named.text() == name))
        .collect()
}

/// What an attribute `#[cfg(..)]` holds.
fn condition(attribute: &str) -> Option<&str> {
    let inner = attribute.strip_prefix("#[")?.trim().strip_prefix("cfg")?;
    inner
        .trim()
        .strip_prefix('(')?
        .strip_suffix(']')?
        .trim()
        .strip_suffix(')')
}

enum Cfg<'a> {
    All(Vec<Cfg<'a>>),
    Any(Vec<Cfg<'a>>),
    Not(Box<Cfg<'a>>),
    Is(&'a str),
}

impl<'a> Cfg<'a> {
    fn parse(text: &'a str) -> Self {
        let text = text.trim();
        let inner = |name: &str| {
            let rest = text.strip_prefix(name)?.trim_start();
            rest.strip_prefix('(')?.strip_suffix(')')
        };
        if let Some(inner) = inner("all") {
            return Self::All(listed(inner).into_iter().map(Self::parse).collect());
        }
        if let Some(inner) = inner("any") {
            return Self::Any(listed(inner).into_iter().map(Self::parse).collect());
        }
        if let Some(inner) = inner("not") {
            return Self::Not(Box::new(Self::parse(inner)));
        }
        Self::Is(text)
    }

    /// Whether some test target of `targets` may have it be `value`; one never said to be
    /// otherwise may.
    fn may_be(&self, value: bool, targets: TestTargets) -> bool {
        match self {
            Self::All(of) if value => of.iter().all(|cfg| cfg.may_be(true, targets)),
            Self::All(of) => of.iter().any(|cfg| cfg.may_be(false, targets)),
            Self::Any(of) if value => of.iter().any(|cfg| cfg.may_be(true, targets)),
            Self::Any(of) => of.iter().all(|cfg| cfg.may_be(false, targets)),
            Self::Not(cfg) => cfg.may_be(!value, targets),
            Self::Is("test") => value,
            Self::Is("debug_assertions") => true,
            Self::Is("unix" | "windows") if targets.wasm => true,
            Self::Is("unix") => value,
            Self::Is("windows") => !value,
            Self::Is(named) => match named.split_once('=') {
                None => !value || targets.cfgs.contains(named),
                Some((key, _)) if key.trim() == "target_arch" => {
                    !value || targets.wasm || !named.contains("wasm")
                }
                Some((key, _)) if key.trim() == "target_os" && !targets.wasm => {
                    value == named.contains("\"linux\"")
                }
                Some(_) => true,
            },
        }
    }
}

/// The parts of `text` between its commas, but those inside parentheses.
fn listed(text: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (at, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts.retain(|part| !part.trim().is_empty());
    parts
}
