use std::process::{Command, ExitCode};

use crate::platform::target_platform;
use crate::quiet::Quiet;
use crate::{Result, buck, deps, in_ci, lock, repository};

const VERIFY_USAGE: &str = "Usage: ./scripts/verify [--check] [--lint] [--tests] [--snapshot-tests] [--thorough] [--verbose]";
const CI_USAGE: &str = "Usage: ./scripts/ci [--check] [--reports BASE OUT] [--bootstrap DIR]";

pub fn verify(arguments: Vec<String>) -> Result<ExitCode> {
    for argument in &arguments {
        if ![
            "--check",
            "--lint",
            "--tests",
            "--snapshot-tests",
            "--thorough",
            "--verbose",
        ]
        .contains(&argument.as_str())
        {
            return Err(VERIFY_USAGE.to_owned());
        }
    }
    run(arguments)
}

pub fn ci(arguments: Vec<String>) -> Result<ExitCode> {
    let mut checked = Vec::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let values = match argument.as_str() {
            "--check" => 0,
            "--bootstrap" => 1,
            "--reports" => 2,
            _ => return Err(CI_USAGE.to_owned()),
        };
        checked.push(argument);
        for _ in 0..values {
            checked.push(arguments.next().ok_or_else(|| CI_USAGE.to_owned())?);
        }
    }
    run(checked)
}

/// ./scripts/verify's rounds, each one buck2 command and projects/monorepo/crates/be-tool-verify reading what it
/// built (projects/monorepo/guides/buck2.md, What verify builds):
///
/// 1. With the lint part, the fixes alone, applied, so the rest checks the tree as they leave it.
/// 2. The main run, on the fixed tree, which accepts the snapshots that changed; a fix left
///    there is an error.
/// 3. Only once it accepted a snapshot, the same run again with those snapshots' tests run once
///    more (`monorepo.again`): what the main run built comes from the cache, and a snapshot that
///    would change again is an error, its test nondeterministic.
fn run(arguments: Vec<String>) -> Result<ExitCode> {
    if parts(&arguments).contains(&"lint") {
        match prepare(&arguments, Some(Round::Fix), &[], None)? {
            Ok((command, _)) => {
                if !finished(command)? {
                    return Ok(ExitCode::FAILURE);
                }
            }
            Err(code) => return Ok(code),
        }
    }
    let accepted = repository().join("target").join("verify-accepted.txt");
    let _ = std::fs::remove_file(&accepted);
    match prepare(&arguments, Some(Round::Main), &[], None)? {
        Ok((mut command, _)) => {
            command.arg("--accepted").arg(&accepted);
            if !finished(command)? {
                return Ok(ExitCode::FAILURE);
            }
        }
        Err(code) => return Ok(code),
    }
    let again: Vec<String> = std::fs::read_to_string(&accepted)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    if again.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    println!();
    println!(
        "Running the same once more, with the tests of the {} snapshots it accepted run again, to check they make the same:",
        again.len()
    );
    let again = Round::Again(again);
    match prepare(&arguments, Some(again), &[], None)? {
        Ok((command, _)) => Ok(match finished(command)? {
            true => ExitCode::SUCCESS,
            false => ExitCode::FAILURE,
        }),
        Err(code) => Ok(code),
    }
}

/// One of ./scripts/verify's rounds (`run`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Round {
    /// The fixes alone (the lint part), applied.
    Fix,
    /// The parts asked for, on the fixed tree.
    Main,
    /// The parts asked for that test, with these accepted snapshots' tests run once more.
    Again(Vec<String>),
}

impl Round {
    /// What projects/monorepo/crates/be-tool-verify's --round calls it.
    fn name(&self) -> &'static str {
        match self {
            Self::Fix => "fix",
            Self::Main => "main",
            Self::Again(_) => "again",
        }
    }

    /// What its manifest, log and event log are named with, under target/.
    fn suffix(&self) -> &'static str {
        match self {
            Self::Fix => "-fix",
            Self::Main => "",
            Self::Again(_) => "-again",
        }
    }
}

/// The parts verify's arguments ask for (projects/monorepo/buck/dev/verify.bxl's --part): lint, tests and
/// snapshot-tests when they name none.
fn parts(arguments: &[String]) -> Vec<&'static str> {
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    let (mut lint, mut tests, mut snapshot_tests) =
        (has("--lint"), has("--tests"), has("--snapshot-tests"));
    let thorough = has("--thorough");
    if !lint && !tests && !snapshot_tests && !thorough {
        (lint, tests, snapshot_tests) = (true, true, true);
    }
    [
        (lint, "lint"),
        (tests, "tests"),
        (snapshot_tests, "snapshot-tests"),
        (thorough, "thorough"),
        (has("--reports"), "reports"),
        (has("--bootstrap"), "bootstrap"),
    ]
    .into_iter()
    .filter_map(|(asked, part)| asked.then_some(part))
    .collect()
}

/// Runs a round's projects/monorepo/crates/be-tool-verify to the end: whether it passed.
fn finished(mut command: Command) -> Result<bool> {
    let status = command.status().map_err(|error| {
        format!(
            "could not run {}: {error}",
            command.get_program().to_string_lossy()
        )
    })?;
    Ok(status.success())
}

/// Runs one of verify's buck2 commands, `round` (none for a run that is the only one, as
/// ./scripts/deploy's), and gives the projects/monorepo/crates/be-tool-verify command that reads what it built with
/// the manifest it printed, or what to exit with when be-tool-verify did not build. `config` is
/// more `-c` settings for the command, and `deploy` a deploy target it builds too.
pub(crate) fn prepare(
    arguments: &[String],
    round: Option<Round>,
    config: &[String],
    deploy: Option<&str>,
) -> Result<std::result::Result<(Command, String), ExitCode>> {
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    let verbose = has("--verbose") || in_ci();
    let asked = parts(arguments);
    // The fix round builds the fixes alone; the again round what tests, which reran.
    let parts: Vec<&str> = match &round {
        Some(Round::Fix) => vec!["lint"],
        Some(Round::Again(_)) => asked
            .iter()
            .copied()
            .filter(|part| ["tests", "snapshot-tests", "thorough"].contains(part))
            .collect(),
        Some(Round::Main) | None => asked.clone(),
    };
    let mut passed: Vec<String> = parts
        .iter()
        .filter(|part| ["lint", "tests", "snapshot-tests", "thorough"].contains(part))
        .map(|part| format!("--{part}"))
        .collect();
    if has("--check") {
        passed.push("--check".to_owned());
    }
    if round.as_ref().is_none_or(|round| *round == Round::Main) {
        // What the reports and the bootstrap part pass on, which only the main run builds.
        let mut rest = arguments.iter();
        while let Some(argument) = rest.next() {
            let values = match argument.as_str() {
                "--bootstrap" => 1,
                "--reports" => 2,
                _ => continue,
            };
            passed.push(argument.clone());
            passed.extend(rest.by_ref().take(values).cloned());
        }
    }
    if let Some(round) = &round {
        passed.extend(["--round".to_owned(), round.name().to_owned()]);
    }
    let suffix = round.as_ref().map_or("", Round::suffix);
    if verbose {
        // unsafe(env)
        unsafe { std::env::set_var("MONOREPO_VERBOSE", "1") };
    }

    // Before buck2, which reads the downloads from the start.
    lock::ensure(has("--check"))?;
    lock::check_members()?;
    deps::ensure(has("--check"))?;
    let buck2 = buck::prepare()?;
    buck::write_build_id()?;
    let target = repository().join("target");
    let manifest = target.join(format!("verify{suffix}-manifest.txt"));
    let log = target.join(format!("verify{suffix}.log"));
    let events = target.join(format!("verify{suffix}-events.json-lines"));
    let _ = std::fs::remove_file(&events);
    passed.extend([
        "--event-log".to_owned(),
        events.to_string_lossy().into_owned(),
    ]);
    let host = target_platform().unwrap_or("linux_x86_64");
    let again = match &round {
        Some(Round::Again(accepted)) => accepted.clone(),
        Some(Round::Fix) => Vec::new(),
        Some(Round::Main) | None => arguments
            .iter()
            .position(|argument| argument == "--reports")
            .and_then(|at| arguments.get(at + 1))
            .map(|base| changed_snapshots(base))
            .unwrap_or_default(),
    };
    let named = target.join(format!("verify{suffix}-again.buckconfig"));
    if !again.is_empty() {
        std::fs::write(&named, again_config(&again))
            .map_err(|error| format!("could not write {}: {error}", named.display()))?;
    }
    let named = (!again.is_empty()).then_some(named.as_path());
    let mut bxl = bxl_arguments(host, &parts, &events, named);
    for setting in config.iter().rev() {
        bxl.splice(1..1, ["-c".to_owned(), setting.clone()]);
    }
    if let Some(target) = deploy {
        bxl.extend(["--deploy".to_owned(), target.to_owned()]);
    }
    let (status, output) = buck::retrying(
        &buck2,
        &bxl,
        false,
        true,
        (!verbose).then_some(log.as_path()),
    )?;
    std::fs::write(&manifest, &output)
        .map_err(|error| format!("could not write {}: {error}", manifest.display()))?;
    if status != 0 {
        passed.push("--build-failed".to_owned());
        if !verbose {
            let mut quiet = Quiet::new(false, 80);
            let text = std::fs::read(&log).unwrap_or_default();
            let mut stdout = std::io::stdout();
            for line in String::from_utf8_lossy(&text).lines() {
                quiet.line(line, &mut stdout);
            }
            quiet.finish(&mut stdout);
        }
    }

    let written = std::fs::read_to_string(&manifest).unwrap_or_default();
    let verify = written
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(kind, _)| *kind == "verify")
        .map(|(_, path)| path.trim_end_matches('\r').to_owned())
        .next_back();
    let Some(verify) = verify.filter(|path| std::path::Path::new(path).exists()) else {
        println!();
        println!("Verification failed: projects/monorepo/crates/be-tool-verify did not build.");
        return Ok(Err(ExitCode::FAILURE));
    };
    let mut command = Command::new(verify);
    command
        .arg("verify")
        .arg(&manifest)
        .args(&passed)
        .current_dir(repository());
    Ok(Ok((command, written)))
}

/// The accepted snapshots a pull request changed since `base`, the files in a
/// package's snapshots/ that differ from where the branch left it and are
/// still there; none when git cannot say.
fn changed_snapshots(base: &str) -> Vec<String> {
    let checkout = repository().to_string_lossy().into_owned();
    let git = |arguments: &[&str]| be_lib_git::git(&[&["-C", &checkout], arguments].concat());
    let Some(from) = git(&["merge-base", base, "HEAD"]) else {
        return Vec::new();
    };
    git(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        from.trim(),
        "HEAD",
        "--",
        ":(glob)projects/**/snapshots/*",
    ])
    .map(|listed| listed.lines().map(str::to_owned).collect())
    .unwrap_or_default()
}

/// The buck2 config that names `again`, the accepted snapshots the pull request changed, as
/// `monorepo.again`, whose tests run a second time (_again in projects/monorepo/buck/dev/test.bzl)
/// even when the checkout already holds what they make. It is a file, as Linux takes no argument
/// over 128 KiB, which the paths of some 1,400 snapshots fill.
pub(crate) fn again_config(again: &[String]) -> String {
    format!("[monorepo]\nagain = {}\n", again.join(","))
}

/// The buck2 command: projects/monorepo/buck/dev/verify.bxl with the parts asked for, which
/// prints the manifest projects/monorepo/crates/be-tool-verify reads, whole even when something
/// fails to build. --keep-going builds everything that can be, so that it
/// reads what did; the tools it runs here are built for host. The event log
/// is for projects/monorepo/crates/be-tool-verify too, which checks from it where Rust links
/// ran (be-tool-verify's links.rs). `again` is the file that again_config was
/// written to, when the pull request changed any snapshot.
pub(crate) fn bxl_arguments(
    host: &str,
    parts: &[&str],
    events: &std::path::Path,
    again: Option<&std::path::Path>,
) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "bxl",
        "--keep-going",
        "--event-log",
        &events.to_string_lossy(),
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(again) = again {
        arguments.extend([
            "--config-file".to_owned(),
            again.to_string_lossy().into_owned(),
        ]);
    }
    arguments.extend(
        [
            "//projects/monorepo/buck/dev/verify.bxl:main",
            "--",
            "--host",
            host,
        ]
        .into_iter()
        .map(str::to_owned),
    );
    for part in parts {
        arguments.extend(["--part".to_owned(), (*part).to_owned()]);
    }
    arguments
}
