use std::process::ExitCode;

use crate::{Result, repository, verify};

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let mut android_id = "com.be3.host".to_owned();
    let mut android_label = "be-host".to_owned();
    let mut downloads = true;
    let mut android = true;
    let mut passed = Vec::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--android-id" | "--android-label" => {
                let value = arguments
                    .next()
                    .ok_or_else(|| format!("deploy: {argument} needs a value"))?;
                if argument == "--android-id" {
                    android_id = value;
                } else {
                    android_label = value;
                }
                continue;
            }
            "--skip-android" => {
                android = false;
                continue;
            }
            "--skip-downloads" => downloads = false,
            _ => {}
        }
        passed.push(argument);
    }
    if !is_application_id(&android_id) {
        return Err(format!(
            "deploy: --android-id takes an Android application id such as com.be3.host, not '{android_id}'"
        ));
    }
    // unsafe(env)
    unsafe {
        std::env::set_var("BE3_PROGRAM_ID", "be-host");
        std::env::set_var("BE3_DEPLOY_DEFAULT_SERVER", "true");
    }
    // The downloads are built for their platforms by the deploy target's own
    // transitions (projects/be3/crates/be-tool-local/defs.bzl), and each skip is a target of
    // its own, so nothing here is buckconfig.
    let target = if !downloads {
        "//projects/be3/crates/be-tool-local:deploy-without-downloads"
    } else if !android {
        "//projects/be3/crates/be-tool-local:deploy-without-android"
    } else {
        "//projects/be3/crates/be-tool-local:deploy"
    };
    // One buck2 command builds the deploy and runs the thorough tests (./scripts/verify
    // --thorough), so the release builds and the tests share the build server; it deploys only
    // once projects/monorepo/crates/be-tool-verify finds every test passed.
    let config = [
        format!("be3.android_id={android_id}"),
        format!("be3.android_label={android_label}"),
    ];
    let (mut check, manifest) =
        match verify::prepare(&["--thorough".to_owned()], None, &config, Some(target))? {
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

fn is_application_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|segment| {
            let mut characters = segment.chars();
            characters
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic())
                && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
        })
}
