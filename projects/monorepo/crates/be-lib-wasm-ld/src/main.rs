fn main() {
    let mut arguments = std::env::args().skip(1);
    let Some(linker) = arguments.next() else {
        eprintln!("usage: wasm-ld LINKER [ARGUMENT]...");
        std::process::exit(2);
    };
    let arguments = match be_lib_wasm_ld::expand(arguments.collect()) {
        Ok(arguments) => be_lib_wasm_ld::for_lld(arguments),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    match std::process::Command::new(&linker).args(arguments).status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("{linker} could not run: {error}");
            std::process::exit(1);
        }
    }
}
