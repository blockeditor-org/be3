use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use crate::quiet::Quiet;
use crate::{Result, buck, repository};

const USAGE: &str = "Usage: ./scripts/test NAME [--update]\n       ./scripts/test //projects/<project>/<path>:<test> [NAME] [--update]";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let mut name = String::new();
    let mut update = false;
    let mut targets = Vec::new();
    for argument in arguments {
        if argument == "--update" {
            update = true;
        } else if argument.starts_with("//") {
            targets.push(argument);
        } else if argument.starts_with('-') || !name.is_empty() {
            return Err(USAGE.to_owned());
        } else {
            name = argument;
        }
    }
    if name.is_empty() && targets.is_empty() {
        return Err(USAGE.to_owned());
    }

    if !name.is_empty()
        && !name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == ':'
        })
    {
        return Err(format!(
            "A test name is letters, digits, underscores and ::, not '{name}'."
        ));
    }
    // unsafe(env)
    unsafe { std::env::set_var("MONOREPO_VERBOSE", "1") };
    let buck2 = buck::prepare()?;
    buck::write_build_id()?;
    let Tests {
        found: mut tests,
        skipped,
        missing,
    } = find(&buck2, &targets)?;
    if tests.is_empty() {
        return Err(format!(
            "Not a test: {}.",
            [skipped, missing].concat().join(", ")
        ));
    }
    // A target without a test of that name is left out: its harness would run none, or, one that
    // runs its tests apart, all of them.
    if !name.is_empty() {
        tests.retain(|test| test.names.iter().any(|names| names.contains(&name)));
        if tests.is_empty() {
            return Err(format!(
                "No test {}has a name that contains '{name}'.\n\
                 A Rust test's name is its module path and its function, such as media::tests::plays::plays for\n\
                 src/media/tests/plays.rs in its crate; NAME may be any part of one.",
                match targets.is_empty() {
                    true => String::new(),
                    false => format!("in {} ", targets.join(", ")),
                }
            ));
        }
    }
    let targets: Vec<String> = tests.iter().map(|test| test.label.clone()).collect();
    eprintln!("Running {}", targets.join(" "));
    let failed = if update {
        update_snapshots(&buck2, &targets, name)?
    } else {
        run(&buck2, &tests, &name)?
    };
    // Last, where the results do not scroll it away.
    if !skipped.is_empty() {
        eprintln!("\nSkipped, as they are no tests: {}.", skipped.join(", "));
    }
    if !missing.is_empty() {
        eprintln!("\nThese do not exist: {}.", missing.join(", "));
    }
    Ok(if failed || !missing.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// A plain run is `buck2 test`, which runs each test where its rule says, from
/// the cache when a worker passed it before, and keeps every test's output in
/// its event log, where the console shows only a failure's: each is printed
/// from there. A run_apart crate's :test is its parts, one a test file,
/// whose test contains NAME. libtest takes every filter as one more to match,
/// so NAME goes to each test, and a part names its own test with --exact
/// (cargo_test in projects/monorepo/buck/rust/defs.bzl), which NAME, a part of that name, does
/// not widen.
fn run(buck2: &Path, tests: &[Found], name: &str) -> Result<bool> {
    let mut chosen = Vec::new();
    for test in tests {
        let parts: Vec<String> = test
            .parts
            .iter()
            .filter(|(_, libtest)| libtest.contains(name))
            .map(|(part, _)| part.clone())
            .collect();
        match parts.is_empty() {
            true => chosen.push(test.label.clone()),
            false => chosen.extend(parts),
        }
    }
    let own = buck::OwnDirectory::new()?;
    let events = own.file("events.json-lines");
    let log = own.file("test.log");
    let mut arguments: Vec<String> = vec![
        "test".into(),
        "--unstable-allow-compatible-tests-on-re".into(),
        "--event-log".into(),
        events.to_string_lossy().into_owned(),
    ];
    arguments.extend(chosen.iter().cloned());
    // --test-arg takes everything after it.
    arguments.extend(["--".into(), "--test-arg".into(), "--nocapture".into()]);
    if !name.is_empty() {
        arguments.push(name.to_owned());
    }
    let (status, _) = buck::retrying(buck2, &arguments, false, true, Some(&log))?;
    be_lib_build_record::report(
        repository(),
        &events,
        &be_lib_build_record::Context::here("test", String::new(), status == 0),
    );
    let results = results(&events)?;
    let mut failed = status != 0;
    let mut reported = BTreeSet::new();
    for result in &results {
        let passed = result.status == PASS || result.status == SKIP || result.status == OMITTED;
        failed |= !passed;
        println!("\n{} {}:", result.name, status_name(result.status));
        let details = result.details.trim_end();
        let details = details
            .strip_suffix("---- STDERR ----")
            .map_or(details, str::trim_end);
        println!("{details}");
        reported.insert(result.name.trim_start_matches("root").to_owned());
    }
    let unreported = chosen
        .iter()
        .any(|target| !reported.contains(target.trim_start_matches("root")));
    if status != 0 && (results.is_empty() || unreported) {
        // What buck2 said, such as why a test did not build.
        let mut quiet = Quiet::new(false, 80);
        let text = std::fs::read(&log).unwrap_or_default();
        let mut stdout = std::io::stdout();
        println!();
        for line in String::from_utf8_lossy(&text).lines() {
            quiet.line(line, &mut stdout);
        }
        quiet.finish(&mut stdout);
    }
    Ok(failed)
}

/// buck2's TestStatus, as its event log writes it.
const PASS: i64 = 1;
const SKIP: i64 = 3;
const OMITTED: i64 = 4;

fn status_name(status: i64) -> &'static str {
    match status {
        PASS => "passed",
        2 => "failed",
        SKIP => "skipped",
        OMITTED => "omitted",
        5 => "failed fatally",
        6 => "timed out",
        _ => "did not finish",
    }
}

struct TestResult {
    name: String,
    status: i64,
    details: String,
}

/// Every TestResult in a buck2 event log written as JSON lines.
fn results(events: &Path) -> Result<Vec<TestResult>> {
    let text = std::fs::read_to_string(events).unwrap_or_default();
    let mut results = Vec::new();
    for line in text.lines() {
        if !line.contains("\"TestResult\"") {
            continue;
        }
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let result = &event["Event"]["data"]["Instant"]["data"]["TestResult"];
        let Some(name) = result["name"].as_str() else {
            continue;
        };
        results.push(TestResult {
            name: name.to_owned(),
            status: result["status"].as_i64().unwrap_or_default(),
            details: result["details"].as_str().unwrap_or_default().to_owned(),
        });
    }
    Ok(results)
}

/// A test ./scripts/test may run, as projects/monorepo/buck/dev/test.bxl's `names` finds it: its
/// label, the full names of its tests (none when its rules name none), and its parts, each a
/// label and the libtest name it runs with --exact.
struct Found {
    label: String,
    names: Vec<String>,
    parts: Vec<(String, String)>,
}

/// What the targets a command names are.
#[derive(Default)]
struct Tests {
    found: Vec<Found>,
    /// Those that are no test.
    skipped: Vec<String>,
    /// Those that do not exist.
    missing: Vec<String>,
}

/// What each of `targets` is, or every test without any.
fn find(buck2: &Path, targets: &[String]) -> Result<Tests> {
    let mut arguments: Vec<String> = ["bxl", "//projects/monorepo/buck/dev/test.bxl:names", "--"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    for target in targets {
        arguments.extend(["--target".to_owned(), target.clone()]);
    }
    let (status, output) = buck::retrying(buck2, &arguments, false, true, None)?;
    if status != 0 {
        return Err("Could not find the tests.".to_owned());
    }
    let mut tests = Tests::default();
    let label = |label: &str| label.strip_prefix("root").unwrap_or(label).to_owned();
    for line in String::from_utf8_lossy(&output).lines() {
        let fields: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
        match fields[..] {
            ["test", test, names] => tests.found.push(Found {
                label: label(test),
                names: std::fs::read_to_string(names)
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect(),
                parts: Vec::new(),
            }),
            ["part", test, part, libtest] => {
                if let Some(owner) = tests
                    .found
                    .iter_mut()
                    .find(|found| found.label == label(test))
                {
                    owner.parts.push((label(part), libtest.to_owned()));
                }
            }
            ["skipped", target] => tests.skipped.push(label(target)),
            ["missing", target] => tests.missing.push(target.to_owned()),
            _ => {}
        }
    }
    Ok(tests)
}

/// --update runs each test as an action through projects/monorepo/buck/dev/test.bxl, which keeps
/// the snapshots it accepted for this to copy into the package's snapshots/. An
/// action's failure is cached like a pass, so target/test-failed keeps the
/// runs whose last record failed, and each is named with --again, with a new
/// --nonce, which goes into those runs' environment alone.
fn update_snapshots(buck2: &Path, targets: &[String], name: String) -> Result<bool> {
    let mut arguments: Vec<String> = [
        "bxl",
        "--keep-going",
        "//projects/monorepo/buck/dev/test.bxl:main",
        "--",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    for target in targets {
        arguments.extend(["--target".to_owned(), target.clone()]);
    }
    arguments.extend([
        "--name".to_owned(),
        name,
        "--update".to_owned(),
        "true".to_owned(),
    ]);
    let failures = repository().join("target/test-failed");
    let failed_before = || -> BTreeSet<String> {
        std::fs::read_to_string(&failures)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let again = failed_before();
    if !again.is_empty() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default();
        arguments.extend(["--nonce".to_owned(), nonce.to_string()]);
        for again in again {
            arguments.extend(["--again".to_owned(), again]);
        }
    }
    let (status, output) = buck::retrying(buck2, &arguments, false, true, None)?;
    let mut failed = status != 0;
    // Read again: another run may have written it meanwhile.
    let mut failed_before = failed_before();
    for line in String::from_utf8_lossy(&output).lines() {
        let Some((target, directory)) = line.trim_end_matches('\r').split_once('\t') else {
            continue;
        };
        let (passed, stale) = report(target, Path::new(directory));
        failed |= stale;
        if passed {
            failed_before.remove(target);
        } else {
            failed = true;
            failed_before.insert(target.to_owned());
        }
    }
    let _ = if failed_before.is_empty() {
        std::fs::remove_file(&failures)
    } else {
        let listed: String = failed_before.into_iter().map(|line| line + "\n").collect();
        std::fs::write(&failures, listed)
    };
    Ok(failed)
}

/// Prints a test's record and accepts the snapshots it changed
/// (be-lib-snapshot-accept): whether it passed and wrote them, and whether any
/// were stale, which fails the command without running the test again.
fn report(target: &str, directory: &Path) -> (bool, bool) {
    let status = std::fs::read_to_string(directory.join("status")).unwrap_or_default();
    let passed = status.trim() == "0";
    println!("\n{target} {}:", if passed { "passed" } else { "failed" });
    let log = std::fs::read(directory.join("log")).unwrap_or_default();
    println!("{}", String::from_utf8_lossy(&log).trim_end());
    let package = target
        .split_once("//")
        .map_or(target, |(_, label)| label)
        .split(':')
        .next()
        .unwrap_or_default();
    let found = be_lib_snapshot_accept::accept(&repository().join(package), directory);
    let mut accepted = passed;
    for snapshot in &found.changed {
        let name = format!(
            "{package}/snapshots/{}",
            snapshot
                .to
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        match snapshot.write() {
            Ok(()) => println!("Accepted {name}: {}", snapshot.why),
            Err(error) => {
                println!("Could not write {name}: {error}");
                accepted = false;
            }
        }
    }
    for snapshot in &found.stale {
        println!(
            "Left {package}/snapshots/{} as it is: it changed after its test compared it; run ./scripts/test --update again.",
            snapshot.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    (accepted, !found.stale.is_empty())
}
