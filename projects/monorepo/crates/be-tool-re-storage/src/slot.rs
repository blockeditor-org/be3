//! An action's slot: which output its result is a version of.
//!
//! On a build server the prelude names outputs by their content: a path such as
//! `buck-out/v2/art/root/third-party/rust/__equivalent-1.0.2__/fa11d9bbecd5f21a/LPPR/equivalent-rlib-diag.args` has the
//! hash of what it holds right after its target's `__NAME__` component (`RUST_LOCAL`, projects/monorepo/buck/platforms/profile.bzl).
//! So the paths in an action's Command change whenever an input does, and two Commands that differ only there make
//! two versions of one output: those hashes are masked. A configuration's hash, which comes right after the cell
//! (`buck-out/v2/art/root/af89a03dc539f4ac/...`) or after `#` in a label, is kept, and so is the rest of the Command
//! (the arguments, the environment, the outputs, the working directory and the platform), which keeps targets and
//! configurations apart. rustc's flags, the target triple among them, are in an `@` file the Command names rather than
//! in the Command itself, so such files' contents count as arguments too. buck2 sends no `target_id` that would say
//! this for it.

use sha2::{Digest as _, Sha256};

use crate::{index::Slot, proto::re};

/// The slot of an action run by this Command, given the contents of the files its `@` arguments name, in order, as
/// far as they were found (`argument_files`). Fields REv2 has since deprecated are read too, for clients that still
/// send them.
#[allow(deprecated)]
pub fn slot(command: &re::Command, argument_files: &[Vec<u8>]) -> Slot {
    let mut hasher = Sha256::new();
    let mut field = |tag: u8, value: &str| {
        let masked = mask(value);
        hasher.update([tag]);
        hasher.update((masked.len() as u64).to_le_bytes());
        hasher.update(masked.as_bytes());
    };
    for argument in &command.arguments {
        field(b'a', argument);
    }
    for file in argument_files {
        for line in String::from_utf8_lossy(file).lines() {
            field(b'f', line);
        }
    }
    let mut environment: Vec<_> = command.environment_variables.iter().collect();
    environment.sort_by(|a, b| a.name.cmp(&b.name));
    for variable in environment {
        field(b'e', &variable.name);
        field(b'v', &variable.value);
    }
    for path in command
        .output_paths
        .iter()
        .chain(&command.output_files)
        .chain(&command.output_directories)
    {
        field(b'o', path);
    }
    field(b'w', &command.working_directory);
    if let Some(platform) = &command.platform {
        for property in &platform.properties {
            field(b'p', &property.name);
            field(b'q', &property.value);
        }
    }
    hasher.finalize().into()
}

/// The slot of an action whose Command is not held: its own.
pub fn own_slot(action: &crate::key::Key) -> Slot {
    let mut hasher = Sha256::new();
    hasher.update(b"action");
    hasher.update(action.hash);
    hasher.update(action.size.to_le_bytes());
    hasher.finalize().into()
}

/// The paths of the files `command`'s `@` arguments name, from the input root.
pub fn argument_files(command: &re::Command) -> Vec<String> {
    command
        .arguments
        .iter()
        .filter_map(|argument| argument.strip_prefix('@'))
        .map(|path| match command.working_directory.as_str() {
            "" => path.to_owned(),
            directory => format!("{directory}/{path}"),
        })
        .collect()
}

/// `value` with the content hashes in its `buck-out` paths replaced by `#`: every path component of eight or more
/// lowercase hex digits that comes right after a `__NAME__` component.
pub fn mask(value: &str) -> String {
    if !value.contains("buck-out") {
        return value.to_owned();
    }
    let mut masked = String::with_capacity(value.len());
    for (at, component) in value.split('/').enumerate() {
        if at > 0 {
            masked.push('/');
        }
        let hashed = component.len() >= 8
            && component
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            && masked.ends_with("__/");
        masked.push_str(if hashed { "#" } else { component });
    }
    masked
}
