use std::process::Command;

/// The browser rasterizer that draws a browser painting (`BrowserSnapshot::render`), built and run
/// through buck.
pub fn renderer() -> Command {
    let mut command = Command::new("./scripts/buck");
    command.args([
        "run",
        "//projects/be3/crates/be-tool-browser-rasterizer:browser-rasterizer",
        "--",
    ]);
    command
}
