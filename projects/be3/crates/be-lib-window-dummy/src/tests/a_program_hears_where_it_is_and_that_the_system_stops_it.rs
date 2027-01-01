use be_lib_window_conformance::unix::{System, in_a_process_of_its_own};
use be_lib_window_conformance::{CASES, Record, Recorder, Step};

use super::*;

/// The window contract's cases that are the system's, which a program with no window hears too. It
/// opens no link, but keeps each.
#[test]
fn a_program_hears_where_it_is_and_that_the_system_stops_it() {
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
                epaper: false,
            };
            let run = Box::new(dummy).run(Box::new(Recorder::new(records)));
            let _ = std::pin::pin!(run).poll(&mut Context::from_waker(Waker::noop()));
        });
        record.ready().expect("it starts");
        for case in CASES {
            if let [step @ (Step::TimeZone { .. } | Step::Stop)] = case.steps {
                system.put(&record, *step);
                record.check(case).expect("the contract holds");
            }
        }
    });
}
