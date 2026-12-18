fn main() -> std::process::ExitCode {
    be_tool_fuzz::main(std::env::args().skip(1).collect())
}
