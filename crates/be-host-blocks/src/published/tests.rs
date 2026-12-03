use super::*;

/// Held by each test that serves an offer (`serve_offer`), which is the process's: one at a time.
static OFFER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Takes `OFFER`, whatever a test that panicked holding it left.
fn offering() -> std::sync::MutexGuard<'static, ()> {
    OFFER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

mod a_relayed_call_is_admitted_only_as_its_apps_own_editor_would_be;
mod a_relayed_call_is_its_instances_app_as_the_host_knows_it;
mod a_relayed_shell_call_is_taken_only_from_an_app_that_can_be_the_shell;
mod a_root_that_stops_takes_what_its_instance_relayed_with_it;
mod the_desktop_interfaces_are_offered_where_the_host_backs_them;
mod the_stacks_own_watches_are_not_relayed_to_its_instance;
