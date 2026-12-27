//! Writes OUT, MODULE with the names of its functions compressed (be-wasm-dylink's `names`).

use std::process::ExitCode;

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [out, module] = arguments else {
        return Err("usage: names OUT MODULE".into());
    };
    let bytes = std::fs::read(module).map_err(|error| format!("cannot read {module}: {error}"))?;
    let packed =
        be_wasm_dylink::names::packed(&bytes).map_err(|error| format!("{module}: {error}"))?;
    std::fs::write(out, packed).map_err(|error| format!("cannot write {out}: {error}"))?;
    Ok(ExitCode::SUCCESS)
}
