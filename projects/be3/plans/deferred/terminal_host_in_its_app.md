# The terminal app brings `terminal-host`

Depends on: native plugins, which run outside the sandbox. No plan covers them yet.

`be TARGET terminal-host` (projects/be3/guides/terminal.md) stays built into `be` when the other apps bring their own
commands (projects/be3/plans/app_commands.md). It starts a shell in a PTY, keeps it running, reads it through a native
terminal emulator and holds a live session for as long as it runs. A command is a wasm guest: it could hold the session,
but has no processes, PTYs or native libraries.

Once an app can ship native code that `be` runs:

- The command goes to the terminal app, named in its manifest like any other, with `terminal_host.rs`,
  `terminal_host/` and `replica.rs` (about 1,500 lines), be-tool-terminal-emulator and portable-pty.
- be-tool-cli loses be-type-terminal, its last dependency on an app's types.
- How be-host puts a terminal host on another machine (`:terminal-host`, `Metadata::for_be`) then ships the plugin too.

Nothing here is designed: it follows what native plugins turn out to be.
