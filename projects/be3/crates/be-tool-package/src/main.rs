use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = arguments.split_first() else {
        eprintln!("usage: package-tools apk|archive|games|hashes|names|plan|stage ...");
        return ExitCode::FAILURE;
    };
    let result = match command.as_str() {
        "apk" => be_tool_package::apk::run(rest),
        "archive" => be_tool_package::archive::run(rest),
        "games" => be_tool_package::games::run(rest),
        "hashes" => be_tool_package::hashes::run(rest),
        "names" => be_tool_package::names::run(rest),
        "plan" => be_tool_package::plan::run(rest),
        "stage" => be_tool_package::stage::run(rest),
        other => Err(format!("unknown command {other}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("package-tools {command}: {message}");
            ExitCode::FAILURE
        }
    }
}
