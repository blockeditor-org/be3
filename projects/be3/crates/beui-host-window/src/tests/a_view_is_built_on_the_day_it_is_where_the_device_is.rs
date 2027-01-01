use be_lib_window_conformance::unix::in_a_process_of_its_own;

use crate::RunOptions;

/// It reads `clock::today` as it is built, before the platform it runs on tells the time zone.
#[test]
fn a_view_is_built_on_the_day_it_is_where_the_device_is() {
    in_a_process_of_its_own(|| {
        // unsafe(env)
        unsafe {
            std::env::set_var("BEUI_PLATFORM", "headless");
            std::env::set_var("TZ", "<suite>-14");
        }
        let ran = crate::block_on(crate::run(RunOptions::default(), || {
            assert_eq!(beui::clock::utc_offset(), 14 * 60 * 60);
            // The process is the test's alone, and its program has shown what it is for.
            std::process::exit(0)
        }));
        panic!("its view was never built: {ran:?}");
    });
}
