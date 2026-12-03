use std::sync::mpsc;

use be_block::{DisplaySettings, DisplaySettingsContent, ThemeKind};
use be_block_content::BlockContent;
use be_block_content::be_block_model::Document;
use be_lib_ui_types::Modifiers;
use be_sdk_root_testing::{
    CATALOG_TOLD, CORE_SHOWS, LOSES_STACK, NOTICE_GONE, NOTICE_SHOWN, PROGRAM_EDITOR,
    RESPAWNS_STACK, SESSION_NAMED, SESSION_SHOWN, SETTINGS_REFUSED, STACK_ACCOUNT, STACK_LET_GO,
    STARTS_STACK,
};
use be_wasm_host::capabilities::{Net, Socket, SocketEvents};
use be_wasm_root_api::{
    LayerSettings, Lifecycle, SettingsBlocks, SettingsKind, SettingsLayer, SettingsWrite,
};

use super::*;

/// A network that reaches nothing: the stack the test starts has a local account.
struct Unreachable;

impl Net for Unreachable {
    fn connect(
        &self,
        _: String,
        _: Vec<be_wasm_capabilities_api::net::Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        events(be_wasm_host::capabilities::SocketEvent::Opened(Err(
            "the test reaches no network".to_owned(),
        )));
        Box::new(Closed)
    }

    fn fetch(
        &self,
        _: be_wasm_capabilities_api::net::Request,
        done: Box<
            dyn FnOnce(
                    Result<
                        be_wasm_capabilities_api::net::Response,
                        be_wasm_capabilities_api::net::Failure,
                    >,
                ) + Send,
        >,
    ) {
        done(Err(be_wasm_capabilities_api::net::Failure::Failed(
            "the test reaches no network".to_owned(),
        )));
    }
}

struct Closed;

impl Socket for Closed {
    fn send(&mut self, _: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Err("the test reaches no network".to_owned()));
    }
}

/// A root built on be-sdk-root spawns the block stack's instance with its grants (a directory
/// of its own, timers, the network and the sandbox, as its host lets it give them) and starts
/// it through `be3:stack`, reaching the stack through the instance (`Reach::Instance`): the
/// local account it adds with `ask-core` the instance keeps in that directory, not the host,
/// and once the root opens the account's organization the instance runs its block stack
/// itself, keeping its objects in that directory too, and shows a session of the organization
/// it made for this device, whose block it names. The root relays the
/// settings the host applies itself: the instance holds the blocks the host names, the host
/// applies what it holds of them, and the host's writes reach them, a write that does not
/// decode refused with a failure the root says, and so is one made once the instance it
/// reaches is gone.
#[test]
fn a_root_spawns_the_block_stack_with_its_grants_and_starts_it() {
    let files = std::env::temp_dir().join(format!("be-root-stack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&files);
    std::fs::create_dir_all(&files).expect("the host's directory is made");
    let mut root = embedding().with_capabilities(be_wasm_sandbox_host::Capabilities {
        net: Some(Arc::new(Unreachable)),
        files: Some(files.clone()),
        type_modules: Some(Arc::new(|app: &str| {
            Err(format!("{app} has no type module here"))
        })),
    });
    let (wake, woken) = mpsc::channel();
    root.on_wake(move || {
        let _ = wake.send(());
    });
    let mut time = 1;
    step(&mut root, time);
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(STARTS_STACK, Modifiers::NONE)),
    )
    .expect("the root takes input");

    let objects = files
        .join(be_sdk_root::stack::STACK_FILES)
        .join("be-objects");
    // What the root says through its host as it goes, which the test reads.
    let mut pages = Vec::new();
    // A wall-clock bound on the wait, not a clock the test reads: the stack runs in real time.
    let started = std::time::Instant::now() + Duration::from_secs(30);
    while !objects.is_dir() {
        time += 1;
        step(&mut root, time);
        pages.extend(root.take_pages());
        if objects.is_dir() {
            break;
        }
        let left = started.saturating_duration_since(std::time::Instant::now());
        assert!(
            !left.is_zero(),
            "the instance runs the block stack of the organization the root opened, keeping its objects in the directory granted it, opened {pages:?}"
        );
        let _ = woken.recv_timeout(left);
    }

    // The accounts database, whose log holds what was added until it is checkpointed.
    let stack = files.join(be_sdk_root::stack::STACK_FILES);
    let kept = || {
        ["accounts.sqlite3", "accounts.sqlite3-wal"]
            .into_iter()
            .filter_map(|name| std::fs::read(stack.join(name)).ok())
            .any(|bytes| {
                bytes
                    .windows(STACK_ACCOUNT.len())
                    .any(|window| window == STACK_ACCOUNT.as_bytes())
            })
    };
    // Added before the root opened its organization, whose block stack keeps the objects.
    assert!(
        kept(),
        "the instance keeps the account the root added through it in its own directory"
    );
    // A wall-clock bound on the wait, not a clock the test reads: the stack runs in real time.
    let deadline = std::time::Instant::now() + Duration::from_secs(20);

    // What the instance shows reaches the root through the instance (`Reach::core`), and so
    // does a notice of its, which goes once dismissed (`Reach::notices`): the root says each
    // through its host.
    let markers = [
        format!("{CORE_SHOWS}{STACK_ACCOUNT}"),
        SESSION_SHOWN.to_owned(),
        NOTICE_SHOWN.to_owned(),
        NOTICE_GONE.to_owned(),
    ];
    let named = |pages: &[(String, bool)]| {
        pages.iter().any(|(page, _)| {
            page.strip_prefix(SESSION_NAMED)
                .is_some_and(|name| !name.is_empty())
        })
    };
    while !markers.iter().all(|marker| {
        pages
            .iter()
            .any(|(page, _): &(String, bool)| page == marker)
    }) || !named(&pages)
    {
        // What woke the host before this frame, the frame takes in.
        while woken.try_recv().is_ok() {}
        time += 1;
        step(&mut root, time);
        let opened = root.take_pages();
        // The root opens the page as it draws the frame, and goes on to dismiss the notice
        // once it hears the answer: the host is woken for that answer, else the root waits on
        // it until whatever wakes the host next.
        let shown = opened.iter().any(|(page, _)| page == NOTICE_SHOWN);
        pages.extend(opened);
        if shown {
            assert!(
                root.owes_step(),
                "the root owes a step with the answer to the page it opened as it drew its frame"
            );
            assert!(woken.try_recv().is_ok(), "and the host is woken for it");
            // Woken: the next frame steps the root with it.
            continue;
        }
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        assert!(
            !left.is_zero(),
            "the root hears what the instance shows and its notices within the deadline, opened {pages:?}"
        );
        let _ = woken.recv_timeout(left);
    }

    // The settings: a this-device display block the instance has never seen holds the default.
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut until = |root: &mut Root, what: &str, done: &mut dyn FnMut(&mut Root) -> bool| loop {
        time += 1;
        step(root, time);
        if done(root) {
            return;
        }
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        assert!(!left.is_zero(), "{what} within the deadline");
        let _ = woken.recv_timeout(left);
    };
    // The catalog the root tells its apps merges the stack's, which it hears through the
    // instance, with the host's program editors (`host.program-editors`): none is told while the
    // host lists none yet, and once it does, its program editor is in the catalog once.
    let told = |page: &str| -> Option<(u64, usize)> {
        let (generation, programs) = page.strip_prefix(CATALOG_TOLD)?.split_once(' ')?;
        Some((generation.parse().ok()?, programs.parse().ok()?))
    };
    assert!(
        !pages.iter().any(|(page, _)| told(page).is_some()),
        "no catalog is told before the host's program editors are heard, told {pages:?}"
    );
    root.show_program_editors(be_sdk_api::ops::encode(&vec![
        be_sdk_api::EditorDescriptor {
            editor: [7; 16],
            edits: be_sdk_api::Edits::Any,
            name: PROGRAM_EDITOR.to_owned(),
            icon_codepoint: String::new(),
            extensions: vec!["txt".to_owned()],
            exporters: Vec::new(),
        },
    ]));
    let mut first = None;
    until(
        &mut root,
        "the root tells its apps the catalog with the host's program editor in it",
        &mut |root: &mut Root| {
            first = first.or(root.take_pages().iter().find_map(|(page, _)| told(page)));
            first.is_some()
        },
    );
    let (first, programs) = first.expect("a catalog is told");
    assert_eq!(programs, 1, "the host's program editor is told once");

    // What happens to the app reaches the instance through the root, which takes each change
    // and, having told the instance, waits for the next.
    for change in [
        Lifecycle::Background,
        Lifecycle::Foreground,
        Lifecycle::Hurried,
    ] {
        until(
            &mut root,
            "the root waits to hear the app's lifecycle",
            &mut |root: &mut Root| root.lifecycle_waits(),
        );
        assert!(root.tell_lifecycle(change), "the root takes {change:?}");
    }

    // The published interfaces go between the host and the instance through the root: what
    // the host published reaches the instance, and the watches its editors keep open reach the
    // host, none while it serves none.
    root.show_published(
        be_wasm_root_api::PublishedOffer::default(),
        vec![be_wasm_root_api::PublishedValue {
            open: 7,
            value: vec![1],
        }],
    );
    let mut watching = None;
    until(
        &mut root,
        "the instance says which published watches its editors keep open",
        &mut |root: &mut Root| {
            watching = watching.take().or(root.take_published_watching());
            watching.is_some()
        },
    );
    assert_eq!(watching.map(|watching| watching.opens), Some(Vec::new()));

    let none = SettingsBlocks {
        every_device: None,
        this_device: None,
    };
    root.show_settings_blocks(
        SettingsBlocks {
            every_device: None,
            this_device: Some([9; 16]),
        },
        none,
    );
    let applied = |theme_now: ThemeKind| {
        move |root: &mut Root| {
            root.take_applied_settings()
                .into_iter()
                .any(|(kind, held)| {
                    kind == SettingsKind::Display && theme(&held) == Some(theme_now)
                })
        }
    };
    until(
        &mut root,
        "the host applies the default the instance holds",
        &mut applied(ThemeKind::Dark),
    );

    let base = DisplaySettings::default();
    let mut wanted = Document::new(&base);
    wanted.apply(&DisplaySettings::set_theme(Some(ThemeKind::Light)));
    root.write_settings(
        SettingsKind::Display,
        vec![SettingsWrite {
            layer: SettingsLayer::ThisDevice,
            base: vec![1, 2, 3],
            wanted: vec![4, 5, 6],
        }],
    );
    until(
        &mut root,
        "the root says the instance refused a write that does not decode",
        &mut |root: &mut Root| {
            root.take_pages()
                .iter()
                .any(|(page, _)| page.starts_with(SETTINGS_REFUSED))
        },
    );
    root.write_settings(
        SettingsKind::Display,
        vec![SettingsWrite {
            layer: SettingsLayer::ThisDevice,
            base: Document::new(&base).encode(),
            wanted: wanted.encode(),
        }],
    );
    until(
        &mut root,
        "the host applies the theme it wrote once the instance holds it",
        &mut applied(ThemeKind::Light),
    );

    // A live instance spawned in its place: the one before is let go of and dropped, and the
    // new one's settings reach the host.
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(RESPAWNS_STACK, Modifiers::NONE)),
    )
    .expect("the root takes input");
    // The new instance's catalog is heard and told the apps afresh, the host's program editor
    // still in it once: the hearing of the one before ended.
    let (mut dropped, mut reapplied, mut retold) = (false, false, false);
    until(
        &mut root,
        "the instance before is dropped, the new one's settings are applied and its catalog told",
        &mut |root: &mut Root| {
            let pages = root.take_pages();
            dropped |= pages.iter().any(|(page, _)| page == STACK_LET_GO);
            for (generation, programs) in pages.iter().filter_map(|(page, _)| told(page)) {
                assert_eq!(programs, 1, "the host's program editor is told once");
                retold |= generation > first;
            }
            reapplied |= root
                .take_applied_settings()
                .iter()
                .any(|(kind, _)| *kind == SettingsKind::Display);
            dropped && reapplied && retold
        },
    );

    // An instance spawned in its place that is gone at once: the host's writes are refused,
    // not lost, and the live one before is dropped too.
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(LOSES_STACK, Modifiers::NONE)),
    )
    .expect("the root takes input");
    let mut refused = false;
    dropped = false;
    root.write_settings(
        SettingsKind::Display,
        vec![SettingsWrite {
            layer: SettingsLayer::ThisDevice,
            base: Document::new(&base).encode(),
            wanted: Document::new(&base).encode(),
        }],
    );
    until(
        &mut root,
        "the root says a write reached no instance, and drops the instance before",
        &mut |root: &mut Root| {
            let pages = root.take_pages();
            dropped |= pages.iter().any(|(page, _)| page == STACK_LET_GO);
            refused |= pages
                .iter()
                .any(|(page, _)| page.starts_with(SETTINGS_REFUSED));
            dropped && refused
        },
    );
    let _ = std::fs::remove_dir_all(&files);
}

/// The theme this device's layer of `held` holds, if it has one.
fn theme(held: &LayerSettings) -> Option<ThemeKind> {
    let content = held.this_device.as_ref()?;
    let settings = DisplaySettingsContent::decode(content).expect("display settings decode");
    Some(settings.root().theme())
}
