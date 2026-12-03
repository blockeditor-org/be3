use super::*;

mod a_change_names_what_it_keeps;
mod a_debug_print_shows_no_token_or_identity_secret;
mod a_hand_over_a_crash_cut_short_is_finished;
mod a_stack_directory_holding_accounts_keeps_them;
mod active_account_round_trips;
mod apps_in_use_persist_across_reopen;
mod client_id_persists_across_reopen;
mod display_settings_persist_across_reopen;
mod fresh_store_has_no_accounts;
mod identity_secrets_belong_to_their_account_and_leave_with_it;
mod input_settings_persist_across_reopen;
mod push_keys_are_made_once_and_a_push_is_shown_once;
mod removing_an_account_clears_active_selection;
mod saved_accounts_and_last_organization_survive_reopen;
mod the_accounts_move_into_the_stacks_directory_with_what_their_log_held;
mod the_last_organization_belongs_to_its_account_and_leaves_with_it;

fn account(server: ServerLocation, email: &str) -> SavedAccount {
    SavedAccount {
        server,
        id: Uuid::new_v4(),
        email: email.into(),
        name: email.into(),
        token: Uuid::new_v4().to_string(),
        last_organization_id: None,
        authorization: None,
    }
}

/// A device's data directory, the stack's directory beneath it, and a scratch directory beside
/// them, removed however the test ends.
struct Directories {
    root: std::path::PathBuf,
    data: std::path::PathBuf,
    stack: std::path::PathBuf,
    scratch: std::path::PathBuf,
}

impl Directories {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("be-host-hand-over-{}", Uuid::new_v4()));
        let data = root.join("data");
        let scratch = root.join("scratch");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&scratch).unwrap();
        Self {
            stack: data.join("stack"),
            root,
            data,
            scratch,
        }
    }
}

impl Drop for Directories {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The names of the files in `directory`, sorted.
fn names(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            entry
                .file_type()
                .unwrap()
                .is_file()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}
