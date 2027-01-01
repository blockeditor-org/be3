use be_block_client::{Credentials, Peer, PeerConfig};
use be_block_content::{BlockContent, BlockMetadata};
use be_block_graph::BlockParent;
use be_block_store::MemoryStore;
use be_server::Running;
use be_type_database::database::{Database, DatabaseContent};
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields, SchemaField};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::blocks::Entry;
use crate::cli::{self, Invocation, Outcome};
use crate::session::Settings;
use crate::tracker::{Assignment, Body, RowView, Tracker};

mod a_block_goes_only_where_its_parent_lets_go_of_it;
mod a_block_in_a_folder_only_its_owner_reads_is_not_downloaded;
mod a_block_only_its_owner_reads_is_not_downloaded;
mod a_cell_of_a_newer_version_says_so_and_is_not_written_over;
mod a_choice_option_takes_a_colour_an_icon_and_closes_rows;
mod a_command_edits_a_block_of_another_apps_type;
mod a_command_of_an_app_be_does_not_link_runs_as_the_program_be_is;
mod a_command_runs_where_a_proxy_signs_in_and_websockets_are_refused;
mod a_command_that_stops_without_exiting_is_named;
mod a_command_that_waits_to_be_typed_to_stops_when_asked;
mod a_command_whose_edit_the_server_refuses_fails;
mod a_command_whose_server_went_away_fails_and_its_edit_is_never_sent;
mod a_csv_export_is_imported_as_rows_with_pages;
mod a_database_moved_to_another_workspace_takes_its_prefix_along;
mod a_deployed_be_hosts_a_block_with_its_releases_app;
mod a_deployed_be_reads_a_block_through_its_releases_type_module;
mod a_download_that_cannot_check_the_blocks_above_is_refused;
mod a_downloaded_block_uploads_as_a_copy_with_new_ids;
mod a_downloaded_chat_keeps_its_signed_log;
mod a_file_is_edited_as_text_under_its_own_name;
mod a_folder_syncs_with_a_directory;
mod a_manifest_says_which_of_its_types_are_frozen;
mod a_manifest_says_which_of_its_types_count_what_is_unread;
mod a_manifest_says_which_of_its_types_have_a_plain_file;
mod a_merged_pull_request_closes_rows_without_a_done_status;
mod a_new_row_takes_each_choice_fields_default;
mod a_page_deleted_or_moved_leaves_its_row_without_one;
mod a_page_saved_elsewhere_keeps_both_changes;
mod a_pull_request_moves_the_rows_it_names;
mod a_reader_sees_edits_a_session_journaled_before_they_are_committed;
mod a_relation_made_by_a_databases_name_links_to_it;
mod a_restarted_terminal_host_keeps_the_history_and_marks_the_restore;
mod a_row_blocked_by_another_shows_as_blocking_there;
mod a_row_id_resolves_through_the_workspaces_prefixes;
mod a_second_be_host_of_an_organization_is_refused;
mod a_spreadsheet_escaped_cell_is_read_as_written;
mod a_terminal_host_encodes_keys_for_the_mode_its_program_set;
mod a_terminal_host_keeps_its_standing_in_its_status_file;
mod a_terminal_host_leaves_the_lease_to_a_stuck_host_before_it_only_for_a_while;
mod a_terminal_host_runs_only_on_the_sandbox_it_was_installed_for;
mod a_terminal_host_shows_it_is_one_from_its_first_presence;
mod a_terminal_host_stands_by_once_a_late_holders_presence_arrives;
mod a_terminal_host_waits_on_each_member_before_it_not_heard_from;
mod a_terminal_host_whose_edit_is_refused_connects_again_and_hosts_once_it_may_edit;
mod a_terminal_host_without_edit_access_holds_no_other_host_off;
mod a_terminal_host_writes_its_shell_into_the_document_for_its_viewers;
mod a_token_is_never_sent_unencrypted_to_another_machine;
mod a_writing_terminal_host_names_itself_again_when_another_writes_over_it;
mod agent_credentials_are_read_as_one_json_bundle;
mod an_agent_reads_and_writes_the_rows_shared_with_it;
mod an_edited_page_keeps_what_someone_else_changed_meanwhile;
mod an_import_links_rows_to_each_other_by_their_old_ids;
mod an_uploaded_table_is_found_by_its_prefix_with_its_content_unread;
mod arguments_parse_into_commands;
mod be_reads_a_block_type_from_the_type_module_staged_beside_it;
mod be_signs_in_with_only_an_injected_authorization_header;
mod blocks_are_listed_and_found_by_short_id_or_name;
mod deployed;
mod keys_sent_to_a_terminal_host_standing_by_reach_the_one_that_writes;
mod malformed_agent_credentials_do_not_disclose_secrets;
mod proxy;
mod proxy_credentials_do_not_need_an_account_token;
mod rows_are_added_filtered_changed_and_given_pages;
mod terminal;
mod the_help_of_an_app_is_printed_with_no_module_started;
mod two_commands_run_at_once;
mod two_terminal_hosts_take_turns_and_the_second_stands_by;

fn sources() -> crate::tracker::Sources {
    Box::new(be_type_bundle::sources)
}

struct Harness(Running);

impl std::ops::Deref for Harness {
    type Target = Running;

    fn deref(&self) -> &Running {
        &self.0
    }
}

impl Harness {
    async fn start() -> Self {
        be_lib_build_id::install("test");
        Self(Running::start(be_server::ServerConfig::OPEN).await)
    }

    async fn owner(&self) -> Peer<MemoryStore> {
        let owner = Peer::connect(
            PeerConfig::new(
                be_block_client::socket_url(&self.url),
                be_block_keys::RecoveryPhrase::generate().secret(),
                Credentials::Token(self.register("owner@example.com", "Owner").await),
            ),
            MemoryStore::new(),
        )
        .await
        .unwrap();
        workspace(&owner, "Tracker").await;
        owner
    }

    async fn stop(self) {
        self.0.stop().await;
    }
}

/// A new block of `block_type` of the owner's, and how an agent given Edit on it signs in.
async fn shared_with_an_agent(
    harness: &Harness,
    owner: &Tracker<MemoryStore>,
    block_type: Uuid,
) -> (Uuid, Settings) {
    let block = Uuid::now_v7();
    let workspace = owner.find("Tracker", |_| true).await.unwrap().id;
    let peer = owner.peer();
    peer.create_block(
        block,
        block_type,
        BlockParent::Block(workspace),
        &BlockMetadata::named("Shared"),
        false,
    )
    .await
    .unwrap();
    (block, an_agent_given(harness, owner, block).await)
}

/// How an agent given Edit on `block` signs in.
async fn an_agent_given(harness: &Harness, owner: &Tracker<MemoryStore>, block: Uuid) -> Settings {
    let (settings, account, identity) = agent(harness, owner, None).await;
    let access = be_block_graph::Access::Edit;
    let peer = owner.peer();
    peer.share(block, account, access, &identity).await.unwrap();
    settings
}

/// An agent of the owner's, bound to `bound_to` when it names a block (which grants it Edit
/// there), and the settings `be` signs in with as it.
async fn agent(
    harness: &Harness,
    owner: &Tracker<MemoryStore>,
    bound_to: Option<Uuid>,
) -> (Settings, Uuid, be_block_keys::PublicIdentity) {
    let phrase = be_block_keys::RecoveryPhrase::generate();
    let public = phrase.secret().public();
    let identity = phrase.secret().identity();
    let peer = owner.peer();
    let organization = peer.organization();
    let account = Uuid::from_bytes(be_block_keys::agent_account(
        peer.account().into_bytes(),
        &phrase.secret().identity(),
    ));
    let bound = match bound_to {
        Some(block) => Some(be_block_protocol::BoundAgent {
            block,
            signed: peer
                .grant_record(
                    block,
                    account,
                    be_block_graph::Access::Edit,
                    phrase.secret().identity(),
                )
                .await
                .expect("signing the agent's grant failed"),
        }),
        None => None,
    };
    let be_block_protocol::CreatedAgent {
        agent,
        token: be_block_protocol::Secret(token),
    } = be_block_client::ask(
        be_block_protocol::write::<be_block_protocol::CreatedAgent, _>(
            &peer.connection(),
            Some(organization),
            be_block_protocol::Op::CreateAgent {
                account,
                name: "Claude".into(),
                recovery: public.0,
                signing: phrase.secret().signing().0,
                contact: be_block_client::contacts::OwnContact::new(
                    be_block_client::contacts::card(
                        peer.account(),
                        peer.keys().identity(),
                        "Owner",
                        "owner@example.com",
                    ),
                    0,
                )
                .seal(&phrase.secret()),
                record: Vec::new(),
                escrow: be_block_client::contacts::seal_pin(
                    &phrase.secret(),
                    organization,
                    &peer.keys().pins(),
                ),
                bound_to: bound,
                member: peer
                    .agent_record(account, phrase.secret().identity())
                    .await
                    .expect("signing the agent in failed"),
            },
        ),
    )
    .await
    .expect("creating the agent failed");
    let credentials = serde_json::json!({
        "server": harness.url,
        "organization": organization,
        "token": token,
        "recovery_phrase": phrase.to_string(),
    })
    .to_string();
    let cache = std::env::temp_dir().join(format!("be-cli-cache-{}", Uuid::new_v4()));
    let settings = Settings::from_values(|name| match name {
        "BE3_AGENT_CREDENTIALS" => Some(credentials.clone()),
        "BE3_CACHE" => Some(cache.to_string_lossy().into_owned()),
        _ => None,
    })
    .unwrap();
    (settings, agent.account, identity)
}

async fn workspace(peer: &Peer<MemoryStore>, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    peer.create_block(
        id,
        be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        &BlockMetadata::named(name),
        false,
    )
    .await
    .unwrap();
    id
}

struct Board {
    database: Uuid,
    status: Uuid,
    project: Uuid,
}

async fn database(
    peer: &Peer<MemoryStore>,
    name: &str,
    prefix: &str,
    fields: &[(&str, DatabaseFieldType, &[&str])],
) -> (Uuid, Vec<Uuid>) {
    let mut content = DatabaseContent::default();
    let mut ids = Vec::new();
    for (field, field_type, options) in fields {
        let (id, edit) = Database::add_field(*field, *field_type);
        content.apply(&edit);
        for option in *options {
            content.apply(&SchemaField::add_option(id, *option).1);
        }
        ids.push(id);
    }
    let database = Uuid::new_v4();
    let parent = peer
        .children(BlockParent::Root)
        .await
        .unwrap()
        .first()
        .map_or(BlockParent::Root, |workspace| {
            BlockParent::Block(workspace.id)
        });
    peer.create_block(
        database,
        DatabaseContent::CONTENT_TYPE,
        parent,
        &BlockMetadata::named(name),
        false,
    )
    .await
    .unwrap();
    content.apply(&Database::set_prefix(prefix));
    peer.save(database, &content, None).await.unwrap();
    (database, ids)
}

async fn edit_table(tracker: &Tracker<MemoryStore>, table: Uuid, edit: &be_block_content::Edit) {
    let peer = tracker.peer();
    let content = peer.open::<DatabaseContent>(table).await.unwrap();
    let mut content = content.unwrap();
    let head = peer.local_head(table);
    content.apply(edit);
    peer.save(table, &content, head).await.unwrap();
    tracker.invalidate().await;
}

/// Gives `table` a relation of its rows to one another, Blocked by, which shows as Blocking.
async fn add_blocked_by(tracker: &Tracker<MemoryStore>, table: Uuid) {
    let (field, mut edit) = Database::add_field("Blocked by", DatabaseFieldType::Relation);
    edit.0
        .extend(SchemaField::set_links_to(field, Some(table)).0);
    edit.0.extend(SchemaField::set_multiple(field, true).0);
    edit.0.extend(SchemaField::set_inverse(field, "Blocking").0);
    edit_table(tracker, table, &edit).await;
}

async fn board(tracker: &Tracker<MemoryStore>) -> Board {
    let peer = tracker.peer();
    let (projects, _) = database(
        peer,
        "Projects",
        "PR",
        &[("Name", DatabaseFieldType::String, &[])],
    )
    .await;
    tracker
        .create(projects, "Launch", &[], Body::Keep)
        .await
        .unwrap();
    let (issues, fields) = database(
        peer,
        "Issues",
        "BE",
        &[
            ("Title", DatabaseFieldType::String, &[]),
            ("Status", DatabaseFieldType::Enum, &["To do", "Done"]),
            ("Project", DatabaseFieldType::Relation, &[]),
        ],
    )
    .await;
    edit_table(
        tracker,
        issues,
        &SchemaField::set_links_to(fields[2], Some(projects)),
    )
    .await;
    Board {
        database: issues,
        status: fields[1],
        project: fields[2],
    }
}

fn pairs(row: &RowView) -> Vec<(String, String)> {
    row.fields
        .iter()
        .map(|field| (field.name.clone(), field.text.clone()))
        .collect()
}

fn set(field: &str, value: &str) -> Assignment {
    Assignment::parse(&format!("{field}={value}")).unwrap()
}

async fn run<S: be_block_store::ObjectStore>(
    tracker: &Tracker<S>,
    line: &str,
) -> Result<String, String> {
    let invocation: Invocation = cli::parse(
        line.split(' ').map(|word| word.replace('_', " ")).collect(),
        || Ok(String::new()),
    )?;
    match cli::run(tracker, &invocation).await? {
        Outcome::Print(text) => Ok(text),
        Outcome::Edit { .. } => Err("the command wanted an editor".to_owned()),
        Outcome::Commands { .. } => Err("the command is the app's".to_owned()),
        Outcome::Watch { .. } => Err("the command wanted to keep watching".to_owned()),
    }
}
