use std::process::{Command, ExitCode};

use serde_json::{Value, json};

const USAGE: &str =
    "usage: rust-project RUST_PROJECT SYSROOT [--also PLATFORM RUSTC_TARGET TARGET,...]...";

/// rust-project.json for every first-party crate on the default platform, and with each
/// `--also` the TARGETs on PLATFORM too, for rustc's RUSTC_TARGET, such as a project's crates
/// that build only for wasm.
pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [rust_project, sysroot, rest @ ..] = arguments else {
        return Err(USAGE.into());
    };
    let mut also = Vec::new();
    let mut rest = rest.iter();
    while let Some(flag) = rest.next() {
        let (Some(platform), Some(target), Some(targets)) = (rest.next(), rest.next(), rest.next())
        else {
            return Err(USAGE.into());
        };
        if flag != "--also" {
            return Err(USAGE.into());
        }
        also.push((platform, target, targets));
    }
    let repository = std::env::current_dir().map_err(|error| error.to_string())?;
    let buck = repository
        .join("scripts/buck")
        .to_string_lossy()
        .into_owned();
    let develop = |extra: &[&str]| -> Result<Value, String> {
        let text = crate::output(
            Command::new(rust_project)
                .args([
                    "develop",
                    "--sysroot",
                    sysroot,
                    "--buck2-command",
                    &buck,
                    "--stdout",
                ])
                .args(extra),
        )?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    };

    println!("Reading the build graph...");
    let mut project = develop(&["//projects/..."])?;
    let mut extra = Vec::new();
    for (platform, target, targets) in also {
        let mut arguments = vec![
            format!("--mode=--target-platforms={platform}"),
            "--rustc-target".to_owned(),
            target.clone(),
        ];
        arguments.extend(targets.split(',').map(str::to_owned));
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        extra.push(develop(&arguments)?);
    }

    let crates = project["crates"]
        .as_array_mut()
        .ok_or("rust-project wrote no crates")?;
    for other in &extra {
        let offset = crates.len() as u64;
        for mut other_crate in other["crates"].as_array().cloned().unwrap_or_default() {
            for dependency in other_crate["deps"].as_array_mut().into_iter().flatten() {
                dependency["crate"] =
                    json!(dependency["crate"].as_u64().unwrap_or_default() + offset);
            }
            crates.push(other_crate);
        }
    }

    let mut runnables: Vec<Value> = project["runnables"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|runnable| runnable["kind"] != "flycheck")
        .collect();
    for runnable in &mut runnables {
        if runnable["program"] == "buck" {
            runnable["program"] = json!(buck);
        }
    }
    runnables.push(json!({
        "program": rust_project,
        "args": ["check", "--buck2-command", buck, "{saved_file}"],
        "cwd": repository,
        "kind": "flycheck",
    }));
    project["runnables"] = json!(runnables);
    let sysroot_src = format!(
        "{}/lib/rustlib/src/rust/library",
        project["sysroot"].as_str().unwrap_or_default()
    );
    project["sysroot_src"] = json!(sysroot_src);

    std::fs::write("rust-project.json", project.to_string()).map_err(|error| error.to_string())?;
    println!("Wrote rust-project.json.");
    Ok(ExitCode::SUCCESS)
}
