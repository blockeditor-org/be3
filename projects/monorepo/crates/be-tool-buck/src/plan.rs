//! buckify's plans (projects/monorepo/buck/rust/buckify.bzl): cargo asked for every build buck2
//! stands in for, in a copy of the workspace projects/monorepo/crates/be-tool-cargo-offline has
//! made that cargo plans offline, and the facts generated from them into
//! OUT/files at their paths from the repository's root.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::Value;

use crate::generate::{Inputs, generate};

const USAGE: &str = "usage: plan OUT WORKSPACE NIGHTLY PLANS [PLAN=TRIPLE]...";

/// One build buck2 stands in for, as cargo would be asked for it, from PLANS, the plans of
/// every project's platforms (plan() in projects/monorepo/buck/platforms/plans.bzl), which is
/// the one place that says which crates each platform builds: defs.bzl makes a crate's targets
/// incompatible with every plan that leaves it out. Every plan names its target, so what cargo
/// builds for the machine running the build - proc macros, build scripts and what they depend
/// on - is told apart from the rest. The first plan, the host's, is made again for each cross
/// platform (PLAN=TRIPLE).
#[derive(serde::Deserialize)]
pub(crate) struct Plan {
    pub(crate) name: String,
    /// `cargo build`, or `cargo test` where there are tests, so the plan has the
    /// dev-dependencies.
    mode: Mode,
    triple: String,
    packages: Packages,
    /// RUSTFLAGS cargo plans under: cargo evaluates [target.'cfg(...)'.dependencies] against
    /// them, so a cfg a platform's crates are built with picks their dependencies.
    #[serde(default)]
    cargo_rustflags: String,
    /// The libraries alone, `--lib`.
    #[serde(default)]
    lib: bool,
    /// Whether the crates' binaries and examples are built for the platform. Without them
    /// `cargo test` still plans them; the facts leave them out, so a crate here only for its
    /// library and tests runs its programs only where they are planned.
    programs: bool,
}

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Build,
    Test,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Packages {
    /// `--workspace`, but these.
    WorkspaceExcept(Vec<Pick>),
    Only(Vec<Pick>),
}

/// Packages a plan names: one by its name, or every workspace crate whose name starts with
/// prefix, but those in except, and with without_examples those with no examples.
#[derive(serde::Deserialize)]
#[serde(untagged)]
pub(crate) enum Pick {
    Named(String),
    Prefix {
        prefix: String,
        #[serde(default)]
        except: Vec<String>,
        #[serde(default)]
        without_examples: bool,
    },
}

/// The plans PLANS holds.
pub(crate) fn read_plans(text: &str) -> Result<Vec<Plan>, String> {
    serde_json::from_str(text).map_err(|error| format!("the plans: {error}"))
}

/// A workspace crate, as the plans pick it.
pub(crate) struct Member {
    pub(crate) name: String,
    pub(crate) examples: bool,
}

impl Pick {
    fn names(&self, members: &[Member], into: &mut Vec<String>) {
        match self {
            Pick::Named(name) => into.push(name.clone()),
            Pick::Prefix {
                prefix,
                except,
                without_examples,
            } => into.extend(
                members
                    .iter()
                    .filter(|member| {
                        member.name.starts_with(prefix.as_str())
                            && !except.contains(&member.name)
                            && !(*without_examples && member.examples)
                    })
                    .map(|member| member.name.clone()),
            ),
        }
    }
}

fn members(metadata: &Value) -> Result<Vec<Member>, String> {
    let ids: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("metadata has no workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut members: Vec<Member> = metadata["packages"]
        .as_array()
        .ok_or("metadata has no packages")?
        .iter()
        .filter(|package| package["id"].as_str().is_some_and(|id| ids.contains(id)))
        .map(|package| Member {
            name: package["name"].as_str().unwrap_or_default().to_owned(),
            examples: package["targets"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|target| {
                    target["kind"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|kind| kind == "example")
                }),
        })
        .collect();
    members.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(members)
}

/// cargo's arguments for one plan.
pub(crate) fn cargo_arguments(plan: &Plan, triple: &str, members: &[Member]) -> Vec<String> {
    let mut arguments: Vec<String> = [
        match plan.mode {
            Mode::Build => "build",
            Mode::Test => "test",
        },
        "--target",
        triple,
    ]
    .map(str::to_owned)
    .to_vec();
    let mut names = Vec::new();
    match &plan.packages {
        Packages::WorkspaceExcept(except) => {
            arguments.push("--workspace".to_owned());
            for pick in except {
                pick.names(members, &mut names);
            }
            for name in names {
                arguments.extend(["--exclude".to_owned(), name]);
            }
        }
        Packages::Only(picks) => {
            for pick in picks {
                pick.names(members, &mut names);
            }
            for name in names {
                arguments.extend(["-p".to_owned(), name]);
            }
        }
    }
    if plan.lib {
        arguments.push("--lib".to_owned());
    }
    // --unit-graph needs the nightly.
    arguments.extend(["--unit-graph", "-Z", "unstable-options", "--locked"].map(str::to_owned));
    arguments
}

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [out, workspace, nightly, plans_path, cross @ ..] = arguments else {
        return Err(USAGE.to_owned());
    };
    let absolute = |path: &str| -> Result<PathBuf, String> {
        std::path::absolute(path).map_err(|error| format!("{path}: {error}"))
    };
    let out = absolute(out)?;
    let workspace = absolute(workspace)?;
    let nightly = absolute(nightly)?;
    let plans_text = crate::read(plans_path)?;
    let every = read_plans(&plans_text)?;
    let host = every.first().ok_or("PLANS names no plan")?;
    let cargo = |arguments: &[String], rustflags: &str| -> Result<Value, String> {
        let mut command = Command::new(nightly.join("bin/cargo"));
        command
            .args(arguments)
            .current_dir(&workspace)
            .env("RUSTC", nightly.join("bin/rustc"));
        if !rustflags.is_empty() {
            command.env("RUSTFLAGS", rustflags);
        }
        serde_json::from_str(&crate::output(&mut command)?)
            .map_err(|error| format!("cargo {}: {error}", arguments.join(" ")))
    };
    let metadata = cargo(
        &[
            "metadata",
            "--all-features",
            "--format-version",
            "1",
            "--locked",
        ]
        .map(str::to_owned),
        "",
    )?;
    let members = members(&metadata)?;
    let mut plans = Vec::new();
    for plan in &every {
        plans.push((
            plan.name.clone(),
            cargo(
                &cargo_arguments(plan, &plan.triple, &members),
                &plan.cargo_rustflags,
            )?,
        ));
    }
    for platform in cross {
        let (name, triple) = platform
            .split_once('=')
            .ok_or_else(|| format!("{platform} is not PLAN=TRIPLE"))?;
        plans.push((
            name.to_owned(),
            cargo(
                &cargo_arguments(host, triple, &members),
                &host.cargo_rustflags,
            )?,
        ));
    }
    let inputs = Inputs {
        metadata,
        plans,
        lock: crate::read(&workspace.join("Cargo.lock").to_string_lossy())?,
        manifest: crate::read(&workspace.join("Cargo.toml").to_string_lossy())?,
        without_programs: every
            .iter()
            .filter(|plan| !plan.programs)
            .map(|plan| plan.name.clone())
            .collect(),
    };
    for (path, text) in generate(&inputs)? {
        write(&out.join("files").join(&path), &text)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}
