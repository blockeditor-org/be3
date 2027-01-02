use be_lib_window_conformance::unix::{System, in_a_process_of_its_own};
use be_lib_window_conformance::{CASES, Record, Recorder, Step};

use super::*;
use crate::Simulation;

/// The window contract's cases that are the system's, which a program with no window hears too, but
/// for a link, which its window only keeps.
#[test]
fn a_program_hears_where_it_is_what_opens_it_and_that_the_system_stops_it() {
    in_a_process_of_its_own(|| {
        let system = System::new();
        let record = Record::default();
        let records = record.clone();
        std::thread::spawn(move || {
            let dummy = Dummy {
                window: WindowSize {
                    size: be_lib_window_conformance::WINDOW,
                    scale: 1.0,
                },
                screen: None,
                displays: Vec::new(),
                top_levels: false,
                epaper: false,
            };
            let run = Box::new(dummy).run(Box::new(Recorder::new(records)));
            let _ = std::pin::pin!(run).poll(&mut Context::from_waker(Waker::noop()));
        });
        record.ready().expect("it starts");
        let size = WindowSize {
            size: be_lib_window_conformance::WINDOW,
            scale: 1.0,
        };
        for case in CASES {
            if case.steps == [Step::OpenLink] {
                let record = Record::default();
                let mut app = Recorder::new(record.clone());
                let mut window = Simulation::new(size, None, app.windows()[0].reports.clone());
                record.open_link();
                app.frame(&mut window);
                window.opened.drain(..).for_each(|url| record.opened(url));
                record.check(case).expect("the contract holds");
            }
            if let [step @ (Step::TimeZone { .. } | Step::Open | Step::Stop)] = case.steps {
                system.put(&record, *step);
                record.check(case).expect("the contract holds");
            }
        }
    });
}
