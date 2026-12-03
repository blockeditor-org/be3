use super::*;

/// Held by each test that serves an offer (`serve_offer`), which is the process's: one at a time.
static OFFER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Takes `OFFER`, whatever a test that panicked holding it left.
fn offering() -> std::sync::MutexGuard<'static, ()> {
    OFFER.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

mod a_relayed_call_is_admitted_only_as_its_apps_own_editor_would_be;
mod a_relayed_call_is_its_instances_app_as_the_host_knows_it;
mod the_desktop_interfaces_are_offered_where_the_host_backs_them;
mod the_stack_publishes_only_the_watches_listed_as_its_own;
mod the_stacks_own_watches_are_not_relayed_to_its_instance;
