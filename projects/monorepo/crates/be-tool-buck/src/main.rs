use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = arguments.split_first() else {
        eprintln!(
            "usage: buck-tools plan|compile-fail|lint-gate|rust-project|resolve|pdfium|fix|test-names|unpinned|unzstd ..."
        );
        return ExitCode::FAILURE;
    };
    let result = match command.as_str() {
        "plan" => be_tool_buck::plan::run(rest),
        "compile-fail" => be_tool_buck::compile_fail::run(rest),
        "lint-gate" => be_tool_buck::lint_gate::run(rest),
        "rust-project" => be_tool_buck::rust_project::run(rest),
        "resolve" => be_tool_buck::resolve::run(rest),
        "pdfium" => be_tool_buck::pdfium::run(rest),
        "fix" => be_tool_buck::fix::run(rest),
        "test-names" => be_tool_buck::test_names::run(rest),
        "unpinned" => be_tool_buck::unpinned::run(rest),
        "unzstd" => be_tool_buck::unzstd::run(rest),
        other => Err(format!("unknown command {other}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("buck-tools {command}: {message}");
            ExitCode::FAILURE
        }
    }
}
