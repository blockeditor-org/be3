use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use be_wasm_guest_echo::Echo;

use super::*;

fn echo() -> (Worker<InProcess<Echo>>, Arc<AtomicUsize>) {
    let wakes = Arc::new(AtomicUsize::new(0));
    let woken = Arc::clone(&wakes);
    let waiting: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let channel = InProcess::start(
        Arc::new(move || {
            woken.fetch_add(1, Ordering::SeqCst);
        }),
        Arc::clone(&waiting),
    );
    (Worker::new(channel, waiting), wakes)
}

fn polled(worker: &mut Worker<InProcess<Echo>>, steps: usize) -> Result<Vec<Vec<u8>>, String> {
    let mut received = Vec::new();
    for _ in 0..steps {
        if let Some(failure) = worker.poll() {
            return Err(failure);
        }
        received.extend(worker.take_received());
    }
    Ok(received)
}

mod a_dropped_guest_thread_ends_though_its_host_holds_a_step;
mod a_guest_acting_on_the_hosts_frames_in_a_step_it_woke_for_is_not_settled;
mod a_guest_threads_own_steps_wake_its_host_only_for_what_they_send;
mod a_guest_threads_panic_is_heard_as_contained;
mod a_guests_own_quiet_steps_wake_its_host_only_while_the_hosts_frames_are_in_flight;
mod a_picture_shows_once_the_frames_it_came_with_were_handed_on;
mod an_in_process_guest_echoes_and_wakes;
mod an_in_process_guest_that_panics_reports_its_panic_message;
