mod browser;
use std::process::ExitCode;

mod apk_sign;
mod changed;
mod ci;
mod deploy;
#[cfg(unix)]
mod icons;
mod previews;
mod rasterize;
#[cfg(unix)]
mod stress;
mod switch;
mod web_icon;
mod web_page;

pub fn run() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next().unwrap_or_default();
    let rest = arguments.collect();
    match command.as_str() {
        "apk-sign" => apk_sign::main(rest),
        "web-icon" => web_icon::main(rest),
        "web-page" => web_page::main(rest),
        "rasterize" => rasterize::main(rest),
        "ci" => ci::main(rest),
        "changed" => changed::main(rest),
        "icons" => icons::main(rest),
        "deploy" => deploy::main(rest),
        "switch-build-server" => switch::main(rest),
        #[cfg(unix)]
        #[cfg(unix)]
        "stress" => stress::main(rest),
        _ => {
            eprintln!(
                "usage: be-tool-local ci|changed|deploy|switch-build-server|stress|rasterize|icons|web-icon|web-page|apk-sign ..."
            );
            ExitCode::FAILURE
        }
    }
}
