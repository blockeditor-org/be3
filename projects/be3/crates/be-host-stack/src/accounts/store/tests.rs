use super::*;

mod a_change_names_what_it_keeps;
mod a_debug_print_shows_no_token_or_identity_secret;
mod a_servers_gateway_has_one_token_whichever_account_is_kept;
mod active_account_round_trips;
mod an_account_is_kept_with_its_gateways_token_or_not_at_all;
mod an_account_whose_server_is_no_address_is_told_unreadable;
mod client_id_persists_across_reopen;
mod every_kept_accounts_database_opens_with_all_it_holds;
mod every_older_database_is_brought_to_the_schema;
mod fresh_store_has_no_accounts;
mod identity_secrets_belong_to_their_account_and_leave_with_it;
mod push_keys_are_made_once_and_a_push_is_shown_once;
mod removing_an_account_clears_active_selection;
mod saved_accounts_and_last_organization_survive_reopen;

fn account(server: ServerLocation, email: &str) -> SavedAccount {
    SavedAccount {
        server,
        id: Uuid::new_v4(),
        email: email.into(),
        name: email.into(),
        token: Uuid::new_v4().to_string(),
        last_organization_id: None,
    }
}
