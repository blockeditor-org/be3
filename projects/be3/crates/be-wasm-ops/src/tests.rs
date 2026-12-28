use super::*;

/// A test interface's method `name`, awaited.
fn method(name: &'static str) -> Method {
    Method {
        id: method_id(name),
        name,
        op: OpKind::Awaited,
    }
}

mod a_call_dropped_at_once_still_reaches_the_host_which_applies_it;
mod a_call_under_an_op_that_ended_is_refused_by_the_guest_itself;
mod a_consumer_cannot_grant_more_than_the_first_window;
mod a_detached_call_sends_no_cancel_and_its_answer_is_ignored;
mod a_dropped_reply_answers_that_it_went_unanswered;
mod a_frame_cut_short_is_refused;
mod a_frame_says_how_secret_what_it_carries_is;
mod a_frame_stepped_into_a_guest_is_zeroed_once_taken_in;
mod a_frames_head_is_read_and_its_parent_dropped_without_decoding_what_it_carries;
mod a_guest_asks_for_a_step_to_send_what_work_outside_one_started;
mod a_guest_looks_at_what_a_step_did_only_where_more_than_a_wait_ran;
mod a_guest_stream_grants_credit_as_it_takes_items;
mod a_guest_stream_tells_a_finished_end_from_a_canceled_one;
mod a_guest_task_awaits_an_import_and_dropping_it_cancels;
mod a_guest_that_tells_its_host_is_answered_nothing;
mod a_host_that_answered_an_op_ignores_its_cancel;
mod a_latest_outlet_sends_only_the_newest_value_once_it_has_room;
mod a_queued_outlet_holds_back_what_it_cannot_send_and_fails_when_full;
mod a_secret_answer_is_zeroed_on_both_sides;
mod a_stream_holds_back_once_a_window_of_bytes_is_in_flight;
mod a_stream_runs_no_further_ahead_than_its_consumer_grants;
mod a_task_awaiting_the_next_step_goes_on_only_in_it_which_the_step_asks_for;
mod a_task_that_wakes_itself_as_it_is_polled_is_polled_once_more;
mod a_task_woken_by_each_of_what_it_waits_on_is_polled_once_per_wake;
mod an_export_ready_at_once_answers_in_the_step_that_read_it;
mod an_export_that_spawns_a_task_as_it_starts_is_still_woken_itself;
mod an_op_is_canceled_when_its_parent_ends;
mod every_op_completes_once_even_after_a_cancel;
mod outlets_hold_back_no_more_bytes_than_their_limit;

/// What keeps a task's waker until it has news, keeping each waker once (`Waker::will_wake`),
/// as an embedded app keeps the root frame that waits for it.
#[derive(Clone, Default)]
pub(crate) struct Keeper(std::rc::Rc<std::cell::RefCell<Vec<std::task::Waker>>>);

impl Keeper {
    pub(crate) fn keep(&self, waker: &std::task::Waker) {
        let mut kept = self.0.borrow_mut();
        if !kept.iter().any(|known| known.will_wake(waker)) {
            kept.push(waker.clone());
        }
    }

    pub(crate) fn news(&self) {
        let woken: Vec<std::task::Waker> = self.0.borrow_mut().drain(..).collect();
        for waker in woken {
            waker.wake();
        }
    }
}

fn deliver(from: &mut Connection, to: &mut Connection) {
    for frame in from.take_outbound() {
        to.receive(&frame).unwrap();
    }
}

fn events(connection: &mut Connection) -> Vec<Incoming> {
    std::iter::from_fn(|| connection.next_event()).collect()
}

/// What a test hands its code to see where it ends up: no buffer freed while `Watching` is
/// armed held it, unless it was zeroed first.
const SENTINEL: &[u8] = b"a-secret-nothing-else-holds";

/// The test binary's allocator: while armed, it notes whether a buffer it frees still holds
/// `SENTINEL`, so a test sees whether a secret was left in memory it gave back. It is one flag
/// for the whole binary, so it assumes one test runs at a time, as `./scripts/test` runs them
/// (each in a process of its own); tests run on threads side by side could set it for each
/// other.
struct Watching;

static ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FREED_UNZEROED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// unsafe(memory)
unsafe impl std::alloc::GlobalAlloc for Watching {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        if ARMED.load(std::sync::atomic::Ordering::SeqCst) && layout.size() >= SENTINEL.len() {
            // Still the caller's until it is freed below.
            let freed = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
            if freed
                .windows(SENTINEL.len())
                .any(|window| window == SENTINEL)
            {
                FREED_UNZEROED.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static WATCHING: Watching = Watching;

/// Runs `run` with the allocator watching, answering whether it freed `SENTINEL` unzeroed.
fn frees_the_sentinel_unzeroed(run: impl FnOnce()) -> bool {
    FREED_UNZEROED.store(false, std::sync::atomic::Ordering::SeqCst);
    ARMED.store(true, std::sync::atomic::Ordering::SeqCst);
    run();
    ARMED.store(false, std::sync::atomic::Ordering::SeqCst);
    FREED_UNZEROED.load(std::sync::atomic::Ordering::SeqCst)
}
