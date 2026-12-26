//! Which commands' actions run on this machine rather than on the build server, which is then their
//! cache: a builder's own builds and tests.

use std::sync::OnceLock;

use be_lib_build_record::Context;
use be_lib_prompt::config_directory;

use crate::buck::BUILD_COMMANDS;
use crate::in_ci;
use crate::platform::target_platform;

/// The file, beside `build-server`, that a builder makes on its machine, which one agent has to itself
/// (projects/monorepo/guides/parallel_agents/protocol.md). A coordinator's, shared by several, has none.
const BUILDER: &str = "builder";

static HERE: OnceLock<bool> = OnceLock::new();

/// Decides it for `command`, bootstrap's own (`buck`, `test`, `verify`...), once.
pub fn decide(command: &str) {
    let builder = config_directory().join(BUILDER).exists() && !in_ci();
    let runs = target_platform() == Some("linux_x86_64");
    let _ = HERE.set(is_here(command, builder, runs));
}

/// `./scripts/buck` and `./scripts/test`, on a builder's machine of the platform the actions run on.
/// Everything else, `./scripts/verify` first of all, builds too much for one machine, and CI runs
/// pull requests' code: they upload nothing, though they read what a builder uploaded, as every
/// build does.
pub(crate) fn is_here(command: &str, builder: bool, runs: bool) -> bool {
    builder && runs && matches!(command, "buck" | "test")
}

/// `arguments` of buck2, asking for it (RUN_HERE in projects/monorepo/buck/platforms/profile.bzl)
/// if it was decided, and uploading nothing of a release, which only the build server makes for a
/// deploy to find. It goes with each command rather than into the generated configuration, whose
/// every change restarts buck2's daemon.
pub fn asked(arguments: &[String]) -> Vec<String> {
    asking(arguments, HERE.get().copied().unwrap_or_default())
}

pub(crate) fn asking(arguments: &[String], here: bool) -> Vec<String> {
    let mut arguments = arguments.to_vec();
    let own = || arguments.iter().take_while(|argument| *argument != "--");
    let releases = own().any(|argument| argument.contains("release"));
    let builds = arguments
        .first()
        .is_some_and(|command| BUILD_COMMANDS.contains(&command.as_str()));
    if here && builds {
        let mut asked = vec!["-c", "monorepo.run_here=true"];
        if releases {
            asked.extend(["-c", "buck2.default_allow_cache_upload=false"]);
        }
        arguments.splice(1..1, asked.into_iter().map(str::to_owned));
    }
    arguments
}

/// What the record of a build of `command` says of it. One whose actions ran here says so in its
/// kind, apart from those the build server ran.
pub fn context(command: &str, passed: bool) -> Context {
    let mut context = Context::here(command, String::new(), passed);
    if HERE.get().copied().unwrap_or_default() {
        context.kind = format!("{command}-builder");
    }
    context
}
