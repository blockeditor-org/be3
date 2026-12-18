//! ./scripts/deploy TARGET [-c SECTION.KEY=VALUE]... [ARGUMENT]...: one buck2 command builds
//! TARGET, a project's deploy target, in release and runs the thorough tests
//! (./scripts/verify --thorough), so that the release builds and the tests share the build
//! server; once projects/monorepo/crates/be-tool-verify finds every test passed, it runs
//! TARGET's command with the ARGUMENTs and `--repository` the checkout.
//!
//! Each `-c` is buckconfig for that command. TARGET's `build_info` attribute, when it has one,
//! is a JSON object whose fields the build's build-info.json carries beside its id
//! (write_build_id in buck.rs).

use std::process::ExitCode;

use crate::{Result, buck, repository, verify};

const USAGE: &str = "Usage: ./scripts/deploy TARGET [-c SECTION.KEY=VALUE]... [ARGUMENT]...";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let mut arguments = arguments.into_iter();
    let target = arguments
        .next()
        .filter(|target| target.starts_with("//") || target.starts_with("root//"))
        .ok_or_else(|| USAGE.to_owned())?;
    let mut config = Vec::new();
    let mut passed = Vec::new();
    while let Some(argument) = arguments.next() {
        if argument == "-c" {
            config.push(arguments.next().ok_or_else(|| USAGE.to_owned())?);
        } else {
            passed.push(argument);
        }
    }
    let buck2 = buck::prepare()?;
    let fields = build_info(&buck2, &target)?;
    // unsafe(env)
    unsafe { std::env::set_var(buck::BUILD_INFO_FIELDS, fields) };
    let (mut check, manifest) =
        match verify::prepare(&["--thorough".to_owned()], None, &config, Some(&target))? {
            Ok(prepared) => prepared,
            Err(code) => return Ok(code),
        };
    let checked = check.status().map_err(|error| {
        format!("could not run projects/monorepo/crates/be-tool-verify: {error}")
    })?;
    if !checked.success() {
        println!("Not deploying: the thorough verify failed.");
        return Ok(ExitCode::FAILURE);
    }
    let arguments = manifest
        .lines()
        .filter_map(|line| line.strip_prefix("deploy\t"))
        .next_back()
        .ok_or("deploy: verify built no deploy command")?;
    let arguments = std::fs::read_to_string(arguments.trim_end_matches('\r'))
        .map_err(|error| format!("could not read {arguments}: {error}"))?;
    let mut arguments = arguments.lines();
    let program = arguments
        .next()
        .ok_or("deploy: the deploy command is empty")?;
    let status = std::process::Command::new(repository().join(program))
        .args(arguments)
        .arg("--repository")
        .arg(repository())
        .args(passed)
        .current_dir(repository())
        .status()
        .map_err(|error| format!("could not run {program}: {error}"))?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// TARGET's `build_info` attribute, a JSON object, or `{}` when it has none.
fn build_info(buck2: &std::path::Path, target: &str) -> Result<String> {
    let arguments: Vec<String> = [
        "uquery",
        target,
        "--output-attribute",
        "build_info",
        "--json",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let (status, output) = buck::retrying(buck2, &arguments, false, true, None)?;
    if status != 0 {
        return Err(format!("deploy: could not find {target}"));
    }
    let found: serde_json::Value = serde_json::from_slice(&output)
        .map_err(|error| format!("deploy: buck2 described {target} in invalid JSON: {error}"))?;
    let fields = found
        .as_object()
        .and_then(|targets| targets.values().next())
        .and_then(|attributes| attributes["build_info"].as_str())
        .unwrap_or("{}");
    serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(fields)
        .map_err(|error| format!("deploy: {target}'s build_info is not a JSON object: {error}"))?;
    Ok(fields.to_owned())
}
