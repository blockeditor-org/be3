use super::*;
use crate::EditorBlock;
use be_block_content::BlockContent as _;
use be_sdk_api::blocks::embed as wire;
use be_sdk_api::blocks::embed::Call;
use be_sdk_api::ops::{OpId, Outcome};
use be_sdk_api::OpeningKind;
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use beui::{Pos2, Rect, pos2, vec2};

const INSTANCE: EditorInstanceId = EditorInstanceId(1);
const REGION: ViewId = ViewId::MAIN;
const PASS: u64 = 1;
const SIZE: Vec2 = vec2(100.0, 100.0);

fn tell(instances: &mut Instances, message: ShellMessage) -> bool {
    instances.shell_call(ShellCall::Tell {
        reply: reply(next_op()),
        instance: INSTANCE,
        messages: vec![message],
    })
}

/// What instances report from now on, heard once the frame's mail is delivered
/// (`host::deliver`).
fn hearing() -> (
    host::Mailbox,
    std::rc::Rc<std::cell::RefCell<Vec<InstanceEvent>>>,
) {
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let into = std::rc::Rc::clone(&heard);
    let (mailbox, post) =
        host::mailbox(move |heard: crate::Heard| into.borrow_mut().push(heard.event));
    crate::events::listen(None, post);
    (mailbox, heard)
}

fn placed() -> Instances {
    placed_on(Uuid::nil(), Uuid::nil())
}

fn placed_on(block: Uuid, block_type: Uuid) -> Instances {
    let mut instances = Instances::default();
    place_editor(&mut instances, INSTANCE, block, block_type);
    instances
}

/// Opens another editor of `block` as `instance`, beside the others in `instances`.
fn place_editor(
    instances: &mut Instances,
    instance: EditorInstanceId,
    block: Uuid,
    block_type: Uuid,
) {
    let block_types = Arc::new(crate::AppCatalog::default());
    let role = InstanceRole::Editor(
        Uuid::nil(),
        EditorBlock {
            id: block,
            block_type,
            view_block: None,
        },
    );
    instances.report_creation(instance, Uuid::nil(), &block_types, role);
}

/// The app calls `method` of a published interface with `args`, its arguments' struct.
fn host_call<A: be_wasm_schema::Encode>(
    instances: &mut Instances,
    method: be_sdk_api::ops::MethodId,
    args: &A,
) -> bool {
    instances.published_call(
        INSTANCE,
        be_sdk_api::ops::Started::new(
            next_op(),
            None,
            method,
            be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(args),
        ),
    )
}

fn child(rect: Rect, follows_view: bool) -> ChildPlacements {
    ChildPlacements {
        instance: INSTANCE,
        view: REGION,
        children: vec![ChildPlacement {
            child: ChildId(1),
            content: ChildContent::Block {
                block_id: [1; 16],
                block_type: [0; 16],
                view_block: None,
                editor: None,
            },
            rect,
            clip: Rect::from_min_size(pos2(-1000.0, -1000.0), vec2(2000.0, 2000.0)),
            own_frame: false,
            top_bar: be_sdk_api::TopBar::Hidden,
            corner_radius: 0.0,
            layer: be_sdk_api::ChildLayer::Below,
            mode: ChildMode::Passive,
            intrinsic: None,
            fit: None,
            rotation: 0.0,
            opacity: 1.0,
            follows_view,
            dialog: None,
            docks: None,
            anchor: None,
            fullscreen: false,
            keyboard_ask: 0,
        }],
        occluders: Vec::new(),
    }
}

fn next_screens(instances: &mut Instances) -> NextScreens {
    instances.next_screens(PASS)
}

static NEXT_OP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_op() -> OpId {
    NEXT_OP.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    static HOST: be_sdk_api::ops::Connection =
        be_sdk_api::ops::Connection::new(be_sdk_api::ops::Side::Host);
}

/// A counter block with one saved head, for revision previews: the block and that head.
fn saved_counter() -> (Uuid, [u8; 32]) {
    use be_block_content::{BlockContent, LiveEdit};
    let block = Uuid::new_v4();
    be_host_stack::hold(block, be_type_example_counter::CounterContent::CONTENT_TYPE);
    be_host_stack::operate(
        block,
        be_type_example_counter::CounterContent::encode_operation(
            &be_type_example_counter::Counter::add(1),
        ),
    );
    be_host_stack::flush_and_send();
    let head = be_host_stack::wait_until("saved the block", |shared| {
        shared.graph.get(block).and_then(|node| node.head)
    });
    (block, *head.hash().as_bytes())
}

/// The editor opens a `revision-preview` of `block` at `commit` as `preview`, and waits on its
/// `opened` as `opened` when it names one.
fn preview_revision(
    instances: &mut Instances,
    preview: OpId,
    opened: Option<OpId>,
    block: Uuid,
    commit: [u8; 32],
) {
    use be_sdk_api::host_services::embed::Call as Services;
    instances.serve(crate::wire::Service {
        instance: INSTANCE,
        call: Services::RevisionPreviewNew {
            resource: be_sdk_api::host_services::embed::RevisionPreview(preview),
            block: block.into_bytes(),
            commit,
        },
    });
    if let Some(opened) = opened {
        instances.serve(crate::wire::Service {
            instance: INSTANCE,
            call: Services::RevisionPreviewOpened {
                this: be_sdk_api::host_services::embed::RevisionPreview(preview),
                reply: reply(opened),
            },
        });
    }
}

/// The previews the stack opened of `block`, each with whether it was let go (1) or not (0):
/// the stack records only a preview's first release.
fn previews_of(block: Uuid) -> Vec<(Uuid, usize)> {
    be_host_stack::read_seen(|shared| {
        shared
            .revision_previews
            .iter()
            .filter(|(id, preview)| preview.source == block && preview.root == **id)
            .map(|(id, _)| {
                let released = shared
                    .released_previews
                    .iter()
                    .filter(|gone| *gone == id)
                    .count();
                (*id, released)
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default()
}

/// What the instance answers until `done` holds of everything it answered and the previews of
/// `block`, waiting on what the stack sends back between tries.
fn answered_until(
    instances: &mut Instances,
    block: Uuid,
    done: impl Fn(&[(OpId, Outcome)], &[(Uuid, usize)]) -> bool,
) -> Vec<(OpId, Outcome)> {
    let mut answers = Vec::new();
    loop {
        let seen = be_host_base::host::letters_posted();
        answers.extend(instances.take_answers());
        if done(&answers, &previews_of(block)) {
            return answers;
        }
        assert!(
            be_host_base::host::wait_for_letter(seen, std::time::Duration::from_secs(30)),
            "nothing more came back: {answers:?} {:?}",
            previews_of(block)
        );
    }
}

fn reply<T, S>(op: OpId) -> be_sdk_api::ops::Reply<T, S> {
    HOST.with(|host| be_sdk_api::ops::Reply::new(host, op))
}

fn call(instances: &mut Instances, call: Call) -> bool {
    instances.blocks_call(INSTANCE, call)
}

fn hold(instances: &mut Instances, block: Uuid, content_type: Uuid) -> OpId {
    let op = next_op();
    assert!(call(
        instances,
        Call::ReplicaNew {
            resource: wire::Replica(op),
            block: block.into_bytes(),
            content_type: content_type.into_bytes(),
        }
    ));
    op
}

fn replica_of(instances: &mut Instances, block: Uuid) -> Option<OpId> {
    let entry = instances.serving.blocks.get(&INSTANCE)?;
    if let Some(op) = entry.held.replica(block) {
        return Some(op);
    }
    let own = entry.role.block().filter(|own| own.id == block)?;
    let content_type = entry
        .content
        .as_ref()
        .map_or(own.block_type, |link| link.content_type);
    Some(hold(instances, block, content_type))
}

fn to_replica(instances: &mut Instances, block: Uuid, message: &FromEditor) -> bool {
    let Some(replica) = replica_of(instances, block) else {
        return false;
    };
    call(
        instances,
        Call::ReplicaSend {
            this: wire::Replica(replica),
            frame: be_sdk_type_api::encode_frame(message),
            reply: reply(next_op()),
        },
    )
}

fn from_replica(instances: &mut Instances, block: Uuid) -> Vec<ToEditor> {
    let replica = instances
        .serving
        .blocks
        .get(&INSTANCE)
        .and_then(|entry| entry.held.replica(block));
    let mut frames = Vec::new();
    instances.relay(|op, frame| {
        if Some(op) == replica {
            frames.extend(be_host_stack::unframe(frame).and_then(|bytes| ToEditor::decode(&bytes)));
        }
        true
    });
    frames
}

mod a_block_an_app_makes_names_the_app_and_the_app_cannot_say_otherwise;
mod a_database_view_given_content_references_its_database;
mod a_failure_an_editor_reports_is_shown_as_a_notice;
mod a_host_component_opens_with_no_view_and_tells_the_shell_nothing;
mod a_host_component_reaches_only_its_own_block_and_asks_no_one;
mod a_paste_names_where_a_cut_reference_was_cut_from_once;
mod a_preview_keeps_the_menu_of_a_tell_and_drops_its_leave;
mod a_publish_right_after_a_revoke_lands_without_waiting;
mod a_published_call_is_acknowledged_in_its_protocols_encoding;
mod a_render_still_asked_is_answered_with_nothing_when_its_instance_goes;
mod a_restarted_app_lets_go_of_its_revision_previews_and_numbers_them_afresh;
mod a_revision_preview_dropped_before_it_opens_is_let_go_once_it_opens;
mod a_revision_preview_dropped_once_open_is_let_go;
mod an_app_grants_or_reveals_access_only_if_its_manifest_allows;
mod an_app_makes_a_blocks_agent_only_if_its_manifest_allows_and_only_for_its_own_block;
mod an_app_makes_an_agent_for_a_block_it_made_only_while_it_sits_alone_in_unfiled;
mod an_app_opening_a_block_whose_create_the_server_refused_is_denied;
mod an_app_opens_a_block_it_made_only_once_the_server_took_it;
mod an_app_seeds_only_blocks_it_holds;
mod an_ask_after_a_restart_counts_afresh;
mod an_earlier_replica_of_a_type_the_host_does_not_link_hears_nothing_of_the_later_ones;
mod an_editor_closing_lets_go_of_its_revision_previews;
mod an_instance_inside_a_checkout_speaks_in_its_local_ids;
mod an_instance_that_stops_keeps_no_opening_waiting;
mod clearing_a_name_names_the_block_after_its_content_at_once;
mod host_calls_are_taken_by_kind_in_the_order_they_came;
mod revision_history_editors_cannot_mutate_any_block;
mod what_a_root_relays_from_a_checkout_names_the_real_blocks;

/// Restarts the instances' app as `Runtime::restart` does.
fn restart(instances: &mut Instances) {
    use be_sdk_app_host::{docks::Docks, run::Run, session::Session};
    let session = || Session::new("Test", None);
    let preferences = be_sdk_api::Preferences::default();
    Run::<()>::new(session(), true, preferences).restart(
        session(),
        preferences,
        "app",
        &mut Docks::default(),
        instances,
    );
    instances.reopen();
}
