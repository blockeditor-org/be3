use be_lib_crate_pins::generated::files_under;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use be_lib_git::git;

mod binds;
mod failures;
mod links;

const USAGE: &str = "usage: verify verify MANIFEST [--build-failed] [--check] [--lint] [--tests] [--app-tests] [--previews BASE OUT] [--bootstrap DIR] [--event-log PATH] [--round fix|main|again] [--accepted PATH]";

/// Which of ./scripts/verify's rounds a run reads (be-tool-bootstrap's verify.rs): the fixes
/// alone, applied; the main run on the fixed tree, where a fix left is an error; or the same run
/// again on the paintings the main run accepted, where a painting that would change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    Fix,
    Main,
    Again,
}

struct Options {
    manifest: PathBuf,
    build_failed: bool,
    check: bool,
    lint: bool,
    tests: bool,
    app_tests: bool,
    thorough: bool,
    previews: Option<(String, PathBuf)>,
    bootstrap: Option<PathBuf>,
    event_log: Option<PathBuf>,
    /// The round this is, or none for a run that is the only one (./scripts/deploy's).
    round: Option<Round>,
    /// Where to list the paintings it accepted, a path a line, which decides whether the
    /// bootstrap runs the round again.
    accepted: Option<PathBuf>,
}

struct Run {
    options: Options,
    built: Vec<(String, PathBuf, PathBuf, bool)>,
    failed: bool,
    stale_crates: bool,
}

pub fn run() -> ExitCode {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_some_and(|first| first == "verify") {
        arguments.remove(0);
    }
    main(arguments)
}

fn main(arguments: Vec<String>) -> ExitCode {
    let options = match parse(arguments.into_iter()) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let manifest = match fs::read_to_string(&options.manifest) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("could not read {}: {error}", options.manifest.display());
            println!("\nVerification failed.");
            return ExitCode::FAILURE;
        }
    };
    let built = manifest
        .lines()
        .filter_map(|line| line.rsplit_once('\t'))
        .map(|(kind, path)| {
            let (kind, package) = kind.split_once('\t').unwrap_or((kind, ""));
            let path = PathBuf::from(path);
            let exists = path.exists();
            (kind.to_owned(), PathBuf::from(package), path, exists)
        })
        .collect();
    let mut run = Run {
        failed: options.build_failed,
        stale_crates: false,
        options,
        built,
    };
    run.verify();
    run.record();
    // The fix round says only what it fixed: the main run after it says what passed.
    if run.options.round == Some(Round::Fix) && !run.failed {
        return ExitCode::SUCCESS;
    }
    println!();
    if run.failed {
        if run.options.build_failed {
            println!(
                "Verification failed: something did not build or a test failed, and buck2 says what above."
            );
            if run.stale_crates {
                println!(
                    "The crates' facts or Cargo.lock were out of date with the Cargo.toml files, so a crate may have lacked a dependency its manifest names: run ./scripts/verify{} again.",
                    if run.options.check {
                        " without --check"
                    } else {
                        ""
                    }
                );
            }
        } else {
            println!("Verification failed.");
        }
        return ExitCode::FAILURE;
    }
    println!("All checks passed.");
    ExitCode::SUCCESS
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let manifest = arguments.next().ok_or("no manifest")?.into();
    let mut options = Options {
        manifest,
        build_failed: false,
        check: false,
        lint: false,
        tests: false,
        app_tests: false,
        thorough: false,
        previews: None,
        bootstrap: None,
        event_log: None,
        round: None,
        accepted: None,
    };
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--build-failed" => options.build_failed = true,
            "--check" => options.check = true,
            "--lint" => options.lint = true,
            "--tests" => options.tests = true,
            "--app-tests" => options.app_tests = true,
            "--thorough" => options.thorough = true,
            "--bootstrap" => options.bootstrap = Some(value()?.into()),
            "--event-log" => options.event_log = Some(value()?.into()),
            "--accepted" => options.accepted = Some(value()?.into()),
            "--round" => {
                options.round = Some(match value()?.as_str() {
                    "fix" => Round::Fix,
                    "main" => Round::Main,
                    "again" => Round::Again,
                    round => return Err(format!("--round is fix, main or again, not {round}")),
                });
            }
            "--previews" => {
                let base = value()?;
                options.previews = Some((base, value()?.into()));
            }
            _ => return Err(format!("unknown argument {argument}")),
        }
    }
    Ok(options)
}

impl Run {
    fn verify(&mut self) {
        if self.options.lint {
            self.executable_bits();
            self.wildcard_binds();
        }
        self.generated();
        self.links();
        if self.options.lint {
            self.fixes();
        }
        self.bootstrap();
        if self.options.app_tests || self.options.thorough {
            self.paintings();
            self.flakes();
        }
        if self.options.app_tests {
            self.unpainted();
        }
        if self.options.previews.is_some() {
            self.local_tools();
        }
    }

    fn local_tools(&mut self) {
        let Some(tool) = self.built("be-tool-local").into_iter().next() else {
            println!(
                "projects/be3/crates/be-tool-local did not build, so the paint previews were not made."
            );
            self.failed = true;
            return;
        };
        let mut command = Command::new(tool);
        command.arg("ci").arg(&self.options.manifest);
        match self.unchecked() {
            failures::Unchecked::All => {
                command.arg("--unchecked-all");
            }
            failures::Unchecked::Packages(packages) => {
                for package in packages {
                    command.arg("--unchecked").arg(package);
                }
            }
        }
        if let Some((base, out)) = &self.options.previews {
            command.arg("--previews").arg(base).arg(out);
        }
        if !command.status().is_ok_and(|status| status.success()) {
            self.failed = true;
        }
    }

    fn built(&self, kind: &str) -> Vec<PathBuf> {
        self.built_in(kind)
            .into_iter()
            .map(|(_, path)| path)
            .collect()
    }

    fn built_in(&self, kind: &str) -> Vec<(PathBuf, PathBuf)> {
        self.built
            .iter()
            .filter(|(each, _, _, exists)| each == kind && *exists)
            .map(|(_, package, path, _)| (package.clone(), path.clone()))
            .collect()
    }

    fn expected(&self, kind: &str) -> usize {
        self.built
            .iter()
            .filter(|(each, _, _, _)| each == kind)
            .count()
    }

    /// The accepted paintings the manifest names as `kind`, as `package/snapshots/NAME`.
    fn expected_paths(&self, kind: &str) -> Vec<PathBuf> {
        self.built
            .iter()
            .filter(|(each, _, _, _)| each == kind)
            .filter_map(|(_, package, path, _)| {
                Some(package.join("snapshots").join(path.file_name()?))
            })
            .collect()
    }

    fn executable_bits(&mut self) {
        let Some(listed) = git(&["ls-files", "-z"]) else {
            self.failed = true;
            return;
        };
        let executable: Vec<&str> = listed
            .split('\0')
            .filter(|path| !path.is_empty() && is_executable(Path::new(path)))
            .filter(|path| {
                let script = path
                    .strip_prefix("scripts/")
                    .is_some_and(|name| !name.contains('/'));
                !script
            })
            .collect();
        if executable.is_empty() {
            return;
        }
        if self.options.check {
            println!("These files are executable; run ./scripts/verify without --check:");
            for path in executable {
                println!("  {path}");
            }
            self.failed = true;
            return;
        }
        for path in executable {
            if let Err(error) = clear_executable(Path::new(path)) {
                println!("Could not make {path} not executable: {error}");
                self.failed = true;
            }
        }
    }

    /// Fails on a Caddyfile or harness that would listen on every interface
    /// (binds.rs).
    fn wildcard_binds(&mut self) {
        let Some(listed) = git(&["ls-files", "-z"]) else {
            self.failed = true;
            return;
        };
        let mut problems = Vec::new();
        for path in listed.split('\0') {
            if path.is_empty() || path.starts_with("external/") || path.starts_with("third-party/")
            {
                continue;
            }
            // A file that is not text, or is gone from the working tree, holds no address.
            if let Ok(text) = fs::read_to_string(path) {
                problems.extend(binds::wildcard_binds(path, &text));
            }
        }
        if problems.is_empty() {
            return;
        }
        println!(
            "These would listen on every interface (projects/be3/guides/hosting.md, \"Listening\"):"
        );
        for problem in problems {
            println!("  {problem}");
        }
        self.failed = true;
    }

    fn generated(&mut self) {
        if let Some(generated) = self.built("buckify").first().cloned() {
            self.stale_crates = self.buckified(&generated, "./scripts/verify");
        }
        if let Some(lock) = self.built("sysroot").first().cloned() {
            let packages = Path::new(be_lib_deps::PACKAGES);
            if !self.options.check && !self.published(&lock, packages) {
                return;
            }
            self.update(&lock, packages);
        }
    }

    /// Uploads each package the resolved list `from` pins that `to` does not, as a file is on our
    /// CDN before anything pins it (projects/monorepo/crates/be-lib-deps). Whether they all are.
    fn published(&mut self, from: &Path, to: &Path) -> bool {
        let read = |path: &Path| {
            fs::read_to_string(path)
                .map_err(|error| format!("could not read {}: {error}", path.display()))
        };
        let new = read(from)
            .and_then(|text| be_lib_deps::packages(&text))
            .and_then(|now| {
                let before = read(to)
                    .and_then(|text| be_lib_deps::packages(&text))
                    .unwrap_or_default();
                Ok(be_lib_deps::new_files(&before, &now))
            });
        let published = new.and_then(|new| {
            let checkout = std::env::current_dir()
                .map_err(|error| format!("could not tell the checkout: {error}"))?;
            be_lib_deps::publish(&checkout, &new)
        });
        if let Err(error) = published {
            println!(
                "Not updated: {}, as its new packages are not on our CDN: {error}",
                to.display()
            );
            self.failed = true;
            return false;
        }
        true
    }

    /// Writes what buckify's action generated into the checkout, as ./scripts/buckify does
    /// (be_lib_crate_pins::generated). Says whether anything was out of date.
    fn buckified(&mut self, generated: &Path, again: &str) -> bool {
        let written = be_lib_crate_pins::generated::write(
            generated,
            Path::new("."),
            self.options.check,
            again,
        );
        self.failed |= written.failed;
        written.stale
    }

    fn links(&mut self) {
        let Some(events) = &self.options.event_log else {
            return;
        };
        let events = fs::read_to_string(events).unwrap_or_default();
        let local = links::local_links(&events);
        if local.is_empty() {
            return;
        }
        println!(
            "These Rust links would run on this machine rather than on a worker; see remote_linking_cxx_toolchain in projects/monorepo/buck/toolchains/defs.bzl:"
        );
        for link in local {
            println!("  {link}");
        }
        self.failed = true;
    }

    /// Sends the build's record to the build server's dashboard (projects/monorepo/crates/be-lib-build-record).
    fn record(&self) {
        let Some(events) = &self.options.event_log else {
            return;
        };
        let options = &self.options;
        let parts: Vec<&str> = [
            (options.lint, "lint"),
            (options.tests, "tests"),
            (options.app_tests, "app-tests"),
            (options.thorough, "thorough"),
            (options.previews.is_some(), "previews"),
            (options.bootstrap.is_some(), "bootstrap"),
        ]
        .into_iter()
        .filter_map(|(asked, part)| asked.then_some(part))
        .chain(match options.round {
            Some(Round::Fix) => Some("fix round"),
            Some(Round::Again) => Some("again round"),
            Some(Round::Main) | None => None,
        })
        .collect();
        let context = be_lib_build_record::Context::here("verify", parts.join(","), !self.failed);
        be_lib_build_record::report(Path::new("."), events, &context);
    }

    fn bootstrap(&mut self) {
        if self.expected("bootstrap") == 0 {
            return;
        }
        let built = self.built("bootstrap").first().cloned();
        match bootstrap::check(
            built.as_deref(),
            self.options.bootstrap.as_deref(),
            self.options.check,
        ) {
            Ok(bootstrap::Outcome::Current) => {}
            Ok(bootstrap::Outcome::Published(lines)) => {
                println!(
                    "projects/monorepo/crates/be-tool-bootstrap changed, so its new release is pinned in scripts/internal/pins:"
                );
                for line in lines {
                    println!("  {line}");
                }
            }
            Ok(bootstrap::Outcome::Stale) => {
                println!(
                    "projects/monorepo/crates/be-tool-bootstrap built from this checkout is not the release scripts/internal/pins names; \
                     CI on a pull request uploads and pins it (projects/monorepo/guides/bootstrap.md)."
                );
                self.failed |= self.options.check;
            }
            Err(message) => {
                println!(
                    "Could not pin projects/monorepo/crates/be-tool-bootstrap's release: {message}"
                );
                self.failed = true;
            }
        }
    }

    fn update(&mut self, from: &Path, to: &Path) -> bool {
        let mut written = be_lib_crate_pins::generated::Written::default();
        be_lib_crate_pins::generated::update(
            from,
            Path::new("."),
            &slashed(to),
            self.options.check,
            &mut written,
        );
        self.failed |= written.failed;
        written.stale
    }

    fn fixes(&mut self) {
        let fixes = self.built("fix");
        let mut changed = Vec::new();
        let mut deleted = BTreeSet::new();
        let mut originals = BTreeSet::new();
        let mut stale = BTreeSet::new();
        let mut added = BTreeSet::new();
        for fix in &fixes {
            let root = fix.join("changed");
            let original = fix.join("original");
            for path in files_under(&root) {
                if read_the_same(&original.join(&path), Path::new(&path)) {
                    if !original.join(&path).exists() {
                        added.insert(path.clone());
                    }
                    changed.push((root.join(&path), path));
                    originals.insert(original.clone());
                } else {
                    stale.insert(path);
                }
            }
            if let Ok(listed) = fs::read_to_string(fix.join("deleted")) {
                for path in listed.lines().filter(|line| !line.is_empty()) {
                    let gone = !Path::new(path).exists();
                    if gone || read_the_same(&original.join(path), Path::new(path)) {
                        deleted.insert(path.to_owned());
                        originals.insert(original.clone());
                    } else {
                        stale.insert(path.to_owned());
                    }
                }
            }
        }
        if !stale.is_empty() {
            println!(
                "These files changed after the fixes read them, so their fixes were left out; run ./scripts/verify again:"
            );
            for path in &stale {
                println!("  {path}");
            }
            self.failed = true;
        }
        if !changed.is_empty() || !deleted.is_empty() {
            if matches!(self.options.round, Some(Round::Main | Round::Again)) {
                println!(
                    "The fix round applied every fix, yet these are left to fix, so they were left as they are: a fix that changes its own output again is not idempotent, or what it reads changed between the rounds:"
                );
                let paths: BTreeSet<&str> = changed.iter().map(|(_, path)| path.as_str()).collect();
                for path in paths.into_iter().chain(deleted.iter().map(String::as_str)) {
                    println!("  {path}");
                }
                self.failed = true;
            } else if self.options.check {
                println!(
                    "The autofixes would change these files; run ./scripts/verify without --check:"
                );
                let paths: BTreeSet<&str> = changed.iter().map(|(_, path)| path.as_str()).collect();
                for path in paths.into_iter().chain(deleted.iter().map(String::as_str)) {
                    println!("  {path}");
                }
                self.failed = true;
            } else {
                println!("Fixed:");
                for (from, path) in &changed {
                    let to = Path::new(path);
                    if create_parent(to).and_then(|()| fs::copy(from, to)).is_ok() {
                        println!("  {path}");
                    } else {
                        println!("  {path} could not be written");
                        self.failed = true;
                    }
                }
                for path in &deleted {
                    match fs::remove_file(path) {
                        Ok(()) => println!("  {path} (deleted)"),
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            println!("  {path} (deleted)");
                        }
                        Err(_) => {
                            println!("  {path} could not be deleted");
                            self.failed = true;
                        }
                    }
                }
                println!(
                    "Until the next ./scripts/verify, the files as they were before these fixes are under {}",
                    one_pattern(&originals)
                );
                // The fix round's fixes are checked by the main run after it.
                if (!added.is_empty() || !deleted.is_empty())
                    && self.options.round != Some(Round::Fix)
                {
                    println!(
                        "These fixes moved code between files, and the build and the tests ran on the files as they were before, so they are unchecked; run ./scripts/verify again to check them."
                    );
                    self.failed = true;
                }
            }
        }
    }

    /// The tests, as "crates/foo:name", whose outputs this build stands behind
    /// (failures.rs): every one when everything built, else those whose
    /// paintings it compared.
    fn ran(&self) -> Option<BTreeSet<String>> {
        if !self.options.build_failed {
            return None;
        }
        let events = self.options.event_log.as_ref().map(fs::read_to_string);
        Some(failures::compared(
            &events.and_then(Result::ok).unwrap_or_default(),
        ))
    }

    fn paintings(&mut self) {
        let expected = self.expected("paintings");
        let directories = self.built_in("paintings");
        let ran = self.ran();
        let mut changed = Vec::new();
        let mut stale = Vec::new();
        let mut earlier = Vec::new();
        for (package, directory) in &directories {
            if !this_builds(ran.as_ref(), package, directory) {
                earlier.extend(
                    be_lib_paint_accept::paintings(&directory.join("changed"))
                        .iter()
                        .filter_map(|painting| {
                            Some(package.join("snapshots").join(painting.file_name()?))
                        }),
                );
                continue;
            }
            let accepted = be_lib_paint_accept::accept(package, directory);
            changed.extend(accepted.changed);
            stale.extend(accepted.stale);
        }
        if !earlier.is_empty() {
            println!(
                "These paintings were left as they are: the build failed and their tests did not compare them in it (they did not run, or were up to date), so they are accepted once a build succeeds:"
            );
            for painting in &earlier {
                println!("  {}", slashed(painting));
            }
        }
        if !stale.is_empty() {
            println!(
                "These paintings changed after their tests compared them, so they were left as they are; run ./scripts/verify again:"
            );
            for painting in &stale {
                println!("  {}", slashed(painting));
            }
            self.failed = true;
        }
        let again = self.options.round == Some(Round::Again);
        if !changed.is_empty() {
            if again {
                println!(
                    "These paintings changed again, painted by the same tests on the same code once their first paintings were accepted, so those tests are nondeterministic (projects/be3/guides/testing_a_gui.md, 6, Writing a test that does not flake); they were left as the first run painted them:"
                );
            } else if self.options.check {
                println!(
                    "These paintings changed; run ./scripts/verify without --check to accept them, then review them on the pull request:"
                );
            } else {
                println!("Accepting the paintings that changed:");
            }
            let mut accepted = Vec::new();
            for painting in &changed {
                println!("  {}: {}", slashed(&painting.to), painting.why);
                if self.options.check || again {
                    continue;
                }
                match painting.write() {
                    Ok(_) => accepted.push(slashed(&painting.to)),
                    Err(_) => {
                        println!("  {} could not be written", slashed(&painting.to));
                        self.failed = true;
                    }
                }
            }
            self.failed |= self.options.check || again;
            if let Some(list) = &self.options.accepted {
                let listed: String = accepted.iter().map(|path| format!("{path}\n")).collect();
                if let Err(error) = fs::write(list, listed) {
                    println!(
                        "Could not list the accepted paintings in {}: {error}",
                        list.display()
                    );
                    self.failed = true;
                }
            }
        }
        // The again round checks what the main run accepted, and leaves the rest to it.
        if again {
            return;
        }
        // Only a run of every test that paints can tell which paintings none of them compared:
        // the app tests' part, with the thorough tests' accepted paintings named as kept when
        // they did not run.
        if !self.options.app_tests
            || expected == 0
            || directories.len() != expected
            || self.options.build_failed
        {
            return;
        }
        let kept = self.expected_paths("kept");
        let used: BTreeSet<PathBuf> = directories
            .iter()
            .flat_map(|(package, directory)| {
                be_lib_paint_accept::paintings(&directory.join("used"))
                    .into_iter()
                    .filter_map(|painting| {
                        Some(package.join("snapshots").join(painting.file_name()?))
                    })
            })
            .chain(kept)
            .collect();
        let unused: Vec<PathBuf> = accepted_paintings(Path::new("crates"))
            .into_iter()
            .filter(|painting| !used.contains(painting))
            .collect();
        if unused.is_empty() {
            return;
        }
        if self.options.check {
            println!(
                "No test compared these paintings; run ./scripts/verify without --check to delete them:"
            );
        } else {
            println!("Deleting the paintings no test compared:");
        }
        for painting in &unused {
            println!("  {}", slashed(painting));
        }
        if self.options.check {
            self.failed = true;
            return;
        }
        for painting in &unused {
            if fs::remove_file(painting).is_err() {
                println!("  {} could not be deleted", slashed(painting));
                self.failed = true;
            }
        }
    }

    /// Whose reports of a second run this build cannot stand behind
    /// (failures.rs): none when everything built.
    fn unchecked(&self) -> failures::Unchecked {
        if !self.options.build_failed {
            return failures::Unchecked::Packages(BTreeSet::new());
        }
        match &self.options.event_log {
            Some(events) => failures::unchecked(&fs::read_to_string(events).unwrap_or_default()),
            None => failures::Unchecked::All,
        }
    }

    /// What the second run of each test whose paintings changed found
    /// (_again in projects/monorepo/buck/dev/test.bzl). It only reports: the paintings the first
    /// run made are the ones accepted. A report whose test failed, or that
    /// something else failing may have left from an earlier build, is not read
    /// (failures.rs).
    fn flakes(&mut self) {
        let unchecked = self.unchecked();
        let ran = self.ran();
        let mut found = Vec::new();
        for (package, directory) in self.built_in("flaky") {
            if !this_builds(ran.as_ref(), &package, &directory) {
                continue;
            }
            if match &unchecked {
                failures::Unchecked::All => true,
                failures::Unchecked::Packages(packages) => packages.contains(&slashed(&package)),
            } {
                continue;
            }
            let flaky = fs::read_to_string(directory.join("flaky")).unwrap_or_default();
            for line in flaky.lines() {
                found.push(format!("  {}: {line}", slashed(&package)));
            }
            if !flaky.is_empty() {
                found.push(format!(
                    "    the second run's paintings and log are in {}",
                    directory.display()
                ));
            }
        }
        if found.is_empty() {
            return;
        }
        println!(
            "These tests painted differently, or failed, when run once more, so these paintings are flaky; fix what the test reads that varies (projects/be3/guides/testing_a_gui.md, 6, Writing a test that does not flake):"
        );
        // The again round runs only to check the paintings the main run accepted: one that
        // varies is nondeterministic, which fails it.
        self.failed |= self.options.round == Some(Round::Again);
        for line in found {
            println!("{line}");
        }
    }

    fn unpainted(&mut self) {
        let missing: Vec<PathBuf> = named_paintings(Path::new("crates"))
            .into_iter()
            .filter(|painting| !painting.exists())
            .collect();
        if missing.is_empty() {
            return;
        }
        if self.options.build_failed {
            println!(
                "A test names each of these paintings but none was written, most likely because the test failed before it painted (its failure is above):"
            );
        } else {
            println!(
                "A test names each of these paintings but none was written: the test passed without reaching its snapshot:"
            );
        }
        for painting in &missing {
            println!("  {}", slashed(painting));
        }
        self.failed = true;
    }
}

/// Whether `directory`, an output of a test in `package`, is this build's: every
/// one is when `ran` is none (everything built), else only one of a test in
/// `ran`, as "crates/foo:name".
pub(crate) fn this_builds(
    ran: Option<&BTreeSet<String>>,
    package: &Path,
    directory: &Path,
) -> bool {
    ran.is_none_or(|ran| owner(package, directory).is_some_and(|test| ran.contains(&test)))
}

/// The test that wrote `directory`, one of its outputs, as "crates/foo:name":
/// buck2 puts a target's outputs at .../PACKAGE/__NAME__/OUTPUT.
fn owner(package: &Path, directory: &Path) -> Option<String> {
    let name = directory.parent()?.file_name()?.to_str()?;
    let name = name.strip_prefix("__")?.strip_suffix("__")?;
    Some(format!("{}:{name}", slashed(package)))
}

fn named_paintings(crates: &Path) -> BTreeSet<PathBuf> {
    let mut names = BTreeSet::new();
    for directory in directories_under(crates) {
        let paints = fs::read_to_string(directory.join("BUCK")).is_ok_and(|build| {
            build.lines().any(|line| {
                line.starts_with("app(")
                    || line.starts_with("app_tests(")
                    || line.trim() == "paints = True,"
            })
        });
        if !paints {
            continue;
        }
        for file in files_under(&directory.join("src")) {
            if !file.ends_with(".rs") {
                continue;
            }
            let Ok(source) = fs::read_to_string(directory.join("src").join(&file)) else {
                continue;
            };
            for painting in literal_snapshots(&source) {
                names.insert(
                    directory
                        .join("snapshots")
                        .join(format!("{painting}.paint")),
                );
            }
        }
    }
    names
}

fn accepted_paintings(crates: &Path) -> Vec<PathBuf> {
    directories_under(crates)
        .into_iter()
        .filter(|directory| directory.join("Cargo.toml").exists())
        .flat_map(|directory| be_lib_paint_accept::paintings(&directory.join("snapshots")))
        .collect()
}

fn directories_under(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir())
                && !entry.file_name().to_string_lossy().starts_with('.')
            {
                pending.push(entry.path());
            }
        }
        found.push(directory);
    }
    found
}

fn literal_snapshots(source: &str) -> Vec<&str> {
    source
        .split(".snapshot(")
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start().strip_prefix('"')?;
            let name = &rest[..rest.find('"')?];
            let plain = !name.is_empty()
                && name.chars().all(|character| {
                    character.is_ascii_alphanumeric() || "_-.".contains(character)
                });
            plain.then_some(name)
        })
        .collect()
}

fn read_the_same(original: &Path, path: &Path) -> bool {
    fs::read(original).ok() == fs::read(path).ok()
}

fn create_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => fs::create_dir_all(parent),
        _ => Ok(()),
    }
}

fn one_pattern(paths: &BTreeSet<PathBuf>) -> String {
    let split: Vec<Vec<_>> = paths
        .iter()
        .map(|path| path.components().collect())
        .collect();
    let Some(first) = split.first() else {
        return String::new();
    };
    if split.len() == 1 {
        return first.iter().collect::<PathBuf>().display().to_string();
    }
    let shortest = split.iter().map(Vec::len).min().unwrap_or(0);
    let shared = |at: &dyn Fn(&Vec<_>) -> _| split.iter().all(|path| at(path) == at(first));
    let prefix = (0..shortest)
        .take_while(|&i| shared(&|path: &Vec<_>| path[i]))
        .count();
    let suffix = (0..shortest - prefix)
        .take_while(|&i| shared(&|path: &Vec<_>| path[path.len() - 1 - i]))
        .count();
    let mut pattern: PathBuf = first[..prefix].iter().collect();
    pattern.push("*");
    pattern.extend(&first[first.len() - suffix..]);
    pattern.display().to_string()
}

fn slashed(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> bool {
    false
}

#[cfg(unix)]
fn clear_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(permissions.mode() & !0o111);
    fs::set_permissions(path, permissions)
}

#[cfg(not(unix))]
fn clear_executable(_: &Path) -> io::Result<()> {
    Ok(())
}

mod bootstrap;

#[cfg(test)]
mod tests;
