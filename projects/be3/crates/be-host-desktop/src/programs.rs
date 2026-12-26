mod installed;
#[cfg(windows)]
pub(crate) use installed::SHELL;

use be_sdk_api::ProgramAction;

use crate::desktop_host::{DesktopHost, Host};

pub use installed::ProgramSource;

type Installed = installed::Programs<<Host as DesktopHost>::Source>;

/// The programs installed, which apps list, launch and run commands through (be3:desktop's
/// `programs` and `program`), and those a shell asks to end (`windows.end-program`).
#[derive(Default)]
pub struct Programs {
    programs: Installed,
    offered: bool,
}

impl Programs {
    pub fn frame(&mut self) {
        let running = Host::running();
        for action in be_host_base::watches::take_calls(be_sdk_api::requested::program) {
            match action {
                ProgramAction::List { icon_size } if running => {
                    self.programs
                        .scan(icon_size.clamp(1, ProgramAction::MAX_ICON_SIZE));
                }
                ProgramAction::Launch { program, launch } if running => {
                    self.programs.launch(&program, launch);
                }
                ProgramAction::Exec { command, launch } => {
                    Host::exec(command, launch);
                }
                ProgramAction::List { .. } | ProgramAction::Launch { .. } => {}
            }
        }
        for window in be_host_base::watches::take_calls(be_sdk_api::requested::end_program) {
            Host::end_program(window);
        }
        if running && !self.offered {
            self.offered = true;
            self.programs.announce();
        }
    }
}
