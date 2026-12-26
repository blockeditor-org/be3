use super::*;
use be_wasm_guest_host::Steps;
use beui::TouchId;

mod a_full_report_of_the_busiest_minute_fits_a_chat;
mod a_report_says_what_each_second_and_the_worst_frames_spent_on_what;
mod a_report_says_what_the_gpus_driver_made_and_kept;
mod frames_past_the_ring_replace_the_oldest;

const REFRESH: Duration = Duration::from_micros(8_333);

fn ms(milliseconds: f64) -> Duration {
    Duration::from_secs_f64(milliseconds / 1000.0)
}

/// A report of a host that started on the frame clock's now, at 120 Hz.
fn report() -> (Report, Instant) {
    let started = beui::reactive::now();
    let mut report = Report::new(started);
    report.refreshes_every(Some(REFRESH));
    (report, started)
}

/// A frame of the runner's that began at `started`, 1.1 ms after its refresh.
fn timing(started: Instant) -> FrameTiming {
    FrameTiming {
        refreshed: Some(beui::native::Refreshed {
            at: started - ms(1.1),
            told: started - ms(0.6),
            heard: started - ms(0.2),
        }),
        started,
        updated: ms(4.0),
        prepared: ms(1.0),
        presented: ms(2.0),
        missed: 0,
        moves: false,
    }
}
