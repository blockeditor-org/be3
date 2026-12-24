//! Writes OUT, MODULE with the plan of its link against each LIBRARY it names
//! (be-wasm-dylink's `planned`), which the host's loaders carry out
//! (projects/be3/guides/app_libraries.md, "Loading").

use std::process::ExitCode;

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [out, module, libraries @ ..] = arguments else {
        return Err("usage: plan OUT MODULE LIBRARY...".into());
    };
    let read =
        |path: &String| std::fs::read(path).map_err(|error| format!("cannot read {path}: {error}"));
    let libraries = libraries.iter().map(read).collect::<Result<Vec<_>, _>>()?;
    let planned = be_wasm_dylink::planned(&read(module)?, &libraries)
        .map_err(|error| format!("{module}: {error}"))?;
    std::fs::write(out, planned).map_err(|error| format!("cannot write {out}: {error}"))?;
    Ok(ExitCode::SUCCESS)
}
