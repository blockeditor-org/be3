//! Switches a server to its NixOS configuration at this checkout's commit
//! (projects/monorepo/guides/servers.md).

use std::{
    io::Write,
    path::Path,
    process::{Command, ExitCode, Stdio},
};

const CONFIGURATIONS: &str = "projects/monorepo/servers";
/// What the configurations read outside their directory: the pins of what buck2 built for them.
const PINS: &str = "third-party/dependencies.lock.json";

/// Switches the build server, where the build helper finds its keys beside the configuration, which
/// cannot hold them: it is public, and so is what a Nix store holds to all who are on the machine.
pub fn main(arguments: Vec<String>) -> ExitCode {
    let result = match arguments.as_slice() {
        [] => build_server(),
        _ => Err("usage: be-tool-local switch-build-server".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("switch-build-server: {error}");
            ExitCode::FAILURE
        }
    }
}

fn build_server() -> Result<(), String> {
    let host = "root@nl.be3.pfg.pw";
    let key = |name: &str| {
        let value = std::env::var(name).unwrap_or_default();
        let value = value.trim();
        (!value.is_empty())
            .then(|| value.to_owned())
            .ok_or(format!("{name} is not set"))
    };
    let storage = key("BUNNY_STORAGE_KEY")?;
    let keystore = key("ANDROID_CI_KEYSTORE_BASE64")?;
    keep(
        host,
        "build-helper.env",
        &format!("BUNNY_STORAGE_KEY={storage}\n"),
    )?;
    keep(host, "ci-keystore.base64", &format!("{keystore}\n"))?;
    switch(Path::new("."), host, "build", &[])
}

/// Has `file` among the build server's secrets hold `secret`, which goes over ssh's input, so that
/// no command line shows it.
fn keep(host: &str, file: &str, secret: &str) -> Result<(), String> {
    println!("ssh {host}: {file}");
    let failed = |error: std::io::Error| format!("could not send {file}: {error}");
    let mut ssh = Command::new("ssh")
        .args([host, &kept("/var/lib/nl-secrets", file)])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let mut input = ssh.stdin.take().expect("its input is a pipe");
    input.write_all(secret.as_bytes()).map_err(failed)?;
    drop(input);
    match ssh.wait().map_err(failed)?.success() {
        true => Ok(()),
        false => Err(format!("{host} did not keep {file}")),
    }
}

/// Writes its input to `file`, and starts the build helper anew if that is another than before.
fn kept(directory: &str, file: &str) -> String {
    format!(
        "set -e
umask 077
mkdir -p {directory}
cd {directory}
cat > {file}.new
if cmp -s {file} {file}.new; then
  rm {file}.new
else
  mv {file}.new {file}
  if systemctl is-active -q build-helper; then systemctl restart build-helper; fi
fi
"
    )
}

/// Switches `host` to the configuration `name` as `repository`'s head has it, with `files` beside
/// that configuration in a directory each is given with.
pub(crate) fn switch(
    repository: &Path,
    host: &str,
    name: &str,
    files: &[(&str, &Path)],
) -> Result<(), String> {
    let archive = std::env::temp_dir().join(format!("be-server-{name}-{}.tar", std::process::id()));
    let archive = archive.display().to_string();
    let mut arguments = vec![
        "-C".to_owned(),
        repository.display().to_string(),
        "archive".to_owned(),
        format!("--output={archive}"),
    ];
    for (directory, file) in files {
        arguments.push(format!("--prefix={CONFIGURATIONS}/{name}/{directory}/"));
        arguments.push(format!("--add-file={}", file.display()));
    }
    arguments.extend(["--prefix=", "HEAD", CONFIGURATIONS, PINS].map(str::to_owned));
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let sent = run("git", &arguments)
        .and_then(|()| run("scp", &[&archive, &format!("{host}:servers.tar")]));
    let _ = std::fs::remove_file(&archive);
    sent?;
    // It says nothing until it is done, and a runner's network drops a silent connection.
    let alive = "ServerAliveInterval=30";
    run("ssh", &["-o", alive, host, &switching(name)])
}

/// What runs on the server. The switch fails if a unit doesn't start, as be-server's doesn't until
/// it answers (projects/monorepo/servers/api), and then what ran before is switched back to. It is a
/// unit of its own, so that it goes on to its end if the connection is lost, and no second one
/// starts beside it.
fn switching(name: &str) -> String {
    r#"since=$(date +%s)
systemd-run --wait --collect --quiet --unit=deploy -E PATH -E HOME --working-directory=/root bash -c '
rm -rf servers && mkdir servers && tar -xf servers.tar -C servers || exit 1
last=$(readlink -f /nix/var/nix/profiles/system)
nixos-rebuild switch --flake "path:/root/servers?dir=CONFIGURATIONS#NAME" && exit 0
if [ "$last" = "$(readlink -f /nix/var/nix/profiles/system)" ]; then
  echo "nothing was switched"
elif nixos-rebuild switch --store-path "$last" --no-reexec; then
  echo "the new configuration does not work, so the last one runs again"
else
  echo "the new configuration does not work, and switching back failed too: look at the server"
fi
exit 1
'
status=$?
journalctl --sync
journalctl -u deploy --since "@$since" --no-pager -o cat
exit $status"#
        .replace("CONFIGURATIONS", CONFIGURATIONS)
        .replace("NAME", name)
}

fn run(program: &str, arguments: &[&str]) -> Result<(), String> {
    println!("{program} {}", arguments.join(" "));
    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("could not run {program}: {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("{program} failed ({status})")),
    }
}

#[cfg(test)]
mod tests;
