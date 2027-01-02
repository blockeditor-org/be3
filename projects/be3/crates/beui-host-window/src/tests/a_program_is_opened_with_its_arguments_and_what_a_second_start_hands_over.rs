use std::cell::RefCell;
use std::path::PathBuf;

use be_lib_window_conformance::unix::in_a_process_of_its_own;
use be_lib_window_services::instance::{Claim, claim};
use beui::WindowId;
use beui::reactive::{Opened, OpenedWith, component, on_opened, view};
use beui::styled::{Root, Text};

use crate::RunOptions;

fn link(name: &str) -> Vec<OpenedWith> {
    vec![OpenedWith::Link(format!("https://example.com/{name}"))]
}

/// Starts the program a second time as it hears what the first was opened with, and ends the
/// process as it hears what the second was.
#[component]
fn Hears(directory: PathBuf) -> Root {
    let heard = RefCell::new(Vec::new());
    on_opened(move |opened| {
        heard.borrow_mut().push(opened);
        if heard.borrow().len() == 1 {
            let Ok(Claim::Running(running)) = claim(&directory) else {
                panic!("this start runs there");
            };
            // A failure ends the process, which would wait for the second start forever.
            std::thread::spawn(move || {
                if let Err(error) = running.hand_over(&link("second")) {
                    eprintln!("the second start handed nothing over: {error}");
                    std::process::exit(1);
                }
            });
            return;
        }
        let _ = std::fs::remove_dir_all(&directory);
        let expected = [
            Opened {
                window: Some(WindowId::MAIN),
                with: link("arguments"),
            },
            Opened {
                window: None,
                with: link("second"),
            },
        ];
        assert_eq!(*heard.borrow(), expected);
        // The process is the test's alone, and its program has shown what it is for.
        std::process::exit(0)
    });
    view! {
        <Root>
            <Text>"Opened"</Text>
        </Root>
    }
}

#[test]
fn a_program_is_opened_with_its_arguments_and_what_a_second_start_hands_over() {
    in_a_process_of_its_own(|| {
        // unsafe(env)
        unsafe {
            std::env::set_var("BEUI_PLATFORM", "headless");
            std::env::set_var("BEUI_RENDERER", "none");
        }
        let directory = std::env::temp_dir().join(format!("beui-opened-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let Ok(Claim::First(instance)) = claim(&directory) else {
            panic!("nobody else runs there");
        };
        let options = RunOptions {
            opened: link("arguments"),
            instance: Some(instance),
            ..RunOptions::default()
        };
        let ran = crate::block_on(crate::run(options, || {
            view! {
                <Hears directory={directory} />
            }
        }));
        panic!("it heard of no second start: {ran:?}");
    });
}
