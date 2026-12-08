use crate::{DIALOG_LAYER, DIALOG_SURFACE};
use be_lib_geometry::pos2;
use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::{
    AgentCredentials, AgentRow, AgentsArea, CoreCommand, CoreSecret, CoreView, HostView,
    MemberRole, MemberRow, MembersArea, RoleChange, SecretCommand,
};

use super::*;

const ME: [u8; 16] = [1; 16];
/// Where the agents' name field is, as `a_root_lists_its_hosts_agents` paints it.
const NAME: be_lib_geometry::Pos2 = pos2(400.0, 358.0);

const GRACE: [u8; 16] = [2; 16];
const BUILDER: [u8; 16] = [3; 16];

/// Hands the root `events` and draws a few frames, answering what it asked of the block stack.
fn asks(root: &mut Root, time: &mut u64, events: Vec<be_lib_ui_types::input::Timed>) -> Vec<Asked> {
    if !events.is_empty() {
        root.input(None, be_lib_ui_types::input::encode(&events))
            .expect("the root takes input");
    }
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
    taken(root)
}

fn key(key: Key) -> Vec<be_lib_ui_types::input::Timed> {
    chord(key, Modifiers::NONE)
}

/// What the root paints its dialog with, a few frames from `*time` on.
fn painting(root: &mut Root, time: &mut u64) -> beui_paint_format::Painting {
    let _ = asks(root, time, Vec::new());
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(DIALOG_SURFACE))
        .map(|(_, painting)| painting)
        .expect("the root paints its dialog")
}

fn members() -> HostView {
    let member = |account, name: &str, role, me, agent| MemberRow {
        account,
        name: name.to_owned(),
        email: format!("{}@example.com", name.to_lowercase()),
        role,
        me,
        agent,
        unsigned: false,
    };
    HostView {
        stack: CoreView {
            organization: Some("Analytical Engines".to_owned()),
            administrator: true,
            members: MembersArea {
                listed: true,
                members: vec![
                    member(GRACE, "Grace", MemberRole::Editor, false, false),
                    member(ME, "Ada", MemberRole::Administrator, true, false),
                    member(BUILDER, "Builder", MemberRole::Editor, false, true),
                ],
                busy: false,
                error: None,
            },
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

fn agents() -> HostView {
    HostView {
        stack: CoreView {
            organization: Some("Analytical Engines".to_owned()),
            agents: AgentsArea {
                listed: true,
                agents: vec![AgentRow {
                    account: BUILDER,
                    name: "Builder".to_owned(),
                }],
                busy: false,
                error: None,
            },
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

#[test]
fn a_root_lists_its_hosts_members_and_agents_and_shows_an_agents_credentials_once() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // An administrator's menu lists the members.
    show_core(&mut root, members());
    let commands = menu(&mut root, &mut time, Entry::Members);
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::ListMembers)]),
        "opening them lists them: {commands:?}"
    );
    show_core(&mut root, members());
    beui_paint_snapshot::assert_painting(
        "a_root_lists_its_hosts_members",
        painting(&mut root, &mut time),
    );

    // A member's role changes; the person themselves and agents have no such buttons.
    let commands = asks(&mut root, &mut time, click(pos2(502.0, 285.0)));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::SetMemberRole(RoleChange {
                account: GRACE,
                role: MemberRole::Administrator
            }))]
        ),
        "Make administrator makes them one: {commands:?}"
    );

    // Removing one asks first: Escape keeps them, Remove removes them.
    let commands = asks(&mut root, &mut time, click(pos2(604.0, 285.0)));
    assert!(commands.is_empty(), "asking removes no one: {commands:?}");
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_removing_a_member",
        painting(&mut root, &mut time),
    );
    let commands = asks(&mut root, &mut time, key(Key::Escape));
    assert!(commands.is_empty(), "Escape keeps them: {commands:?}");
    assert!(
        layer_of(&step(&mut root, time), DIALOG_LAYER).is_some(),
        "the list stays open"
    );
    let _ = asks(&mut root, &mut time, click(pos2(604.0, 285.0)));
    let commands = asks(&mut root, &mut time, click(pos2(516.0, 348.0)));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::RemoveMember(GRACE))]
        ),
        "Remove removes them: {commands:?}"
    );
    let _ = asks(&mut root, &mut time, key(Key::Escape));
    assert!(
        !layer_of(&step(&mut root, time), DIALOG_LAYER).is_some(),
        "Escape closes the list"
    );

    // F11 lists the agents; a name makes one, whose credentials come back once.
    let commands = menu(&mut root, &mut time, Entry::Agents);
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::ListAgents)]),
        "opening them lists them: {commands:?}"
    );
    show_core(&mut root, agents());
    let listed = painting(&mut root, &mut time);
    beui_paint_snapshot::assert_painting("a_root_lists_its_hosts_agents", listed.clone());
    let _ = asks(&mut root, &mut time, click(NAME));
    let _ = asks(
        &mut root,
        &mut time,
        [
            ImeEvent::Enabled,
            ImeEvent::CommitText("Indexer".to_owned()),
        ]
        .into_iter()
        .map(|event| Input::Ime(event).into())
        .collect(),
    );
    let _ = asks(&mut root, &mut time, key(Key::Enter));
    let requests = root.take_secret_requests();
    let [(id, SecretCommand::CreateAgent(name))] = requests.as_slice() else {
        panic!("Create agent asks for one: {requests:?}");
    };
    assert_eq!(name, "Indexer");
    root.answer_secret(
        *id,
        Some(CoreSecret::Agent(AgentCredentials {
            name: "Indexer".to_owned(),
            bundle: Password::from(
                r#"{"server":"https://example.com","token":"t0ken"}"#.to_owned(),
            ),
            proxy_bundle: Password::from(
                r#"{"authentication":"proxy","server":"https://example.com"}"#.to_owned(),
            ),
            proxy_header: Password::from("Bearer t0ken".to_owned()),
        })),
    );
    beui_paint_snapshot::assert_painting(
        "a_root_shows_an_agents_credentials",
        painting(&mut root, &mut time),
    );
    // The field's own Copy copies them.
    let _ = asks(&mut root, &mut time, click(pos2(592.0, 335.0)));
    assert_eq!(root.take_copies().len(), 1, "Copy copies them once");
    // A stray press on the scrim leaves them showing: they cannot be had again.
    let commands = asks(&mut root, &mut time, click(pos2(8.0, 8.0)));
    assert!(commands.is_empty(), "the press asks nothing: {commands:?}");
    assert!(
        layer_of(&step(&mut root, time), DIALOG_LAYER).is_some(),
        "a press on the scrim leaves the credentials showing"
    );

    // Closed, they go: opened again, the agents show without them.
    let _ = asks(&mut root, &mut time, key(Key::Escape));
    let _ = menu(&mut root, &mut time, Entry::Agents);
    assert_eq!(
        painting(&mut root, &mut time),
        listed,
        "reopened, no credentials are held"
    );
    let _ = asks(&mut root, &mut time, click(NAME));
    // While an agent is being made the dialog stays open, its credentials not to be lost:
    // Escape waits, and so does a question of the host's, until they come.
    let _ = asks(
        &mut root,
        &mut time,
        [
            ImeEvent::Enabled,
            ImeEvent::CommitText("Crawler".to_owned()),
        ]
        .into_iter()
        .map(|event| Input::Ime(event).into())
        .collect(),
    );
    root.input(None, be_lib_ui_types::input::encode(&key(Key::Enter)))
        .expect("the root takes input");
    root.input(None, be_lib_ui_types::input::encode(&key(Key::Escape)))
        .expect("the root takes input");
    show_core(&mut root, {
        let base = agents();
        HostView {
            stack: CoreView {
                switch_discards: true,
                ..base.stack
            },
            ..base
        }
    });
    let _ = asks(&mut root, &mut time, Vec::new());
    let requests = root.take_secret_requests();
    let [(id, SecretCommand::CreateAgent(name))] = requests.as_slice() else {
        panic!("Create agent asks for one, Escape cancelling nothing: {requests:?}");
    };
    assert_eq!(name, "Crawler");
    assert!(
        layer_of(&step(&mut root, time), DIALOG_LAYER).is_some(),
        "the agents stay"
    );
    let waiting = painting(&mut root, &mut time);
    root.answer_secret(
        *id,
        Some(CoreSecret::Agent(AgentCredentials {
            name: "Crawler".to_owned(),
            bundle: Password::from(
                r#"{"server":"https://example.com","token":"t0ken"}"#.to_owned(),
            ),
            proxy_bundle: Password::from(
                r#"{"authentication":"proxy","server":"https://example.com"}"#.to_owned(),
            ),
            proxy_header: Password::from("Bearer t0ken".to_owned()),
        })),
    );
    assert_ne!(
        painting(&mut root, &mut time),
        listed,
        "the credentials come, and show"
    );
    // Shown, Escape closes them, and the question waiting opens.
    let _ = asks(&mut root, &mut time, key(Key::Escape));
    let discard = painting(&mut root, &mut time);
    assert_ne!(
        discard, listed,
        "the host's question opens once the agents close"
    );
    assert_ne!(
        waiting, discard,
        "while the agent was made, the question waited"
    );
    let _ = asks(&mut root, &mut time, key(Key::Escape));
    show_core(&mut root, agents());
    let _ = asks(&mut root, &mut time, Vec::new());

    let _ = menu(&mut root, &mut time, Entry::Agents);
    let _ = taken(&mut root);
    let commands = asks(&mut root, &mut time, click(pos2(594.0, 294.0)));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::RemoveAgent(BUILDER))]
        ),
        "Remove removes the agent: {commands:?}"
    );
}
