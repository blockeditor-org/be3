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
    LayerSettings, Lifecycle, PushAnswer, PushAskKind, SettingsKind, SettingsLayer, SettingsWrite,
    StartConfig,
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
/// How far the frame clock moves a frame.
const FRAME: Duration = Duration::from_millis(16);

/// How many frames each wait of the test takes at most.
const FRAMES: usize = 3000;

/// The test's root under `sim`, as be-sim-host runs one: its instances step in rounds, which
/// also poll what the host does for them, and read a virtual clock that each frame moves on.
struct Sim {
    rounds: Arc<be_sim::Rounds>,
    base: std::time::Instant,
    now: Duration,
}

impl Sim {
    fn new() -> Self {
        let rounds = Arc::new(be_sim::Rounds::scheduled(
            be_sim::Run::Parallel,
            be_sim::Schedule::Canonical,
        ));
        rounds.poll(be_sim::Polled::new());
        Self {
            rounds,
            base: be_wasm_host::Clock::origin(),
            now: Duration::ZERO,
        }
    }

    fn pace(&self, root: Root) -> Root {
        let mut root = root.paced(Arc::clone(&self.rounds) as _);
        root.hold_clock(Some(self.base));
        root
    }

    /// Moves the clock on by a frame and draws one, then runs the rounds left, as the root's
    /// instances would run between frames.
    fn frame(&mut self, root: &mut Root) {
        self.now += FRAME;
        root.hold_clock(Some(self.base + self.now));
        self.rounds.polled().advance_to(self.now);
        let time = u64::try_from(self.now.as_nanos()).expect("in range");
        step(root, time);
        for _ in 0..10_000 {
            if self.rounds.round().expect("the rounds run") == 0 && !self.rounds.wanted() {
                return;
            }
        }
        panic!("the root's instances still had steps to run after 10000 rounds between frames");
    }
}

#[test]
fn a_root_spawns_the_block_stack_with_its_grants_and_starts_it() {
    let files = std::env::temp_dir().join(format!("be-root-stack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&files);
    std::fs::create_dir_all(&files).expect("the host's directory is made");
    let mut sim = Sim::new();
    let root = embedding_unpaced()
        .with_capabilities(be_wasm_sandbox_host::Capabilities {
            net: Some(Arc::new(Unreachable)),
            files: Some(files.clone()),
            // No type module here.
            type_modules: Some(Arc::default()),
            ..Default::default()
        })
        // A tablet's profile, unlike a computer's, holds display settings of its own, so the
        // instance holds a block for this device's layer of them.
        .with_stack_start(StartConfig {
            dev_workspace: None,
            device: be_wasm_root_api::DeviceClass::Tablet,
            device_name: "Tablet".to_owned(),
            desktop: false,
            apps: Vec::new(),
            build: None,
            utc_offset: 0,
        });
    let mut root = sim.pace(root);
    let (wake, woken) = mpsc::channel();
    root.on_wake(move || {
        let _ = wake.send(());
    });
    sim.frame(&mut root);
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
    // Under `sim` the instance runs as the root's frames do, and its timers on their clock: each
    // frame moves it on by one, and a bound on the frames bounds the wait.
    let mut frames = 0;
    while !objects.is_dir() {
        frames += 1;
        assert!(
            frames < FRAMES,
            "the instance runs the block stack of the organization the root opened, keeping its objects in the directory granted it, opened {pages:?}"
        );
        sim.frame(&mut root);
        pages.extend(root.take_pages());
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
    let mut frames = 0;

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
        frames += 1;
        assert!(
            frames < FRAMES,
            "the root hears what the instance shows and its notices within a bound, opened {pages:?}"
        );
        // What woke the host before this frame, the frame takes in.
        while woken.try_recv().is_ok() {}
        sim.frame(&mut root);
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
    }

    // The settings: a this-device display block the instance has never seen holds the default.
    let mut until = |root: &mut Root, what: &str, done: &mut dyn FnMut(&mut Root) -> bool| {
        for _ in 0..FRAMES {
            sim.frame(root);
            if done(root) {
                return;
            }
        }
        panic!("{what} within a bound");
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

    // What happens to the app, and what the platform tells of the device's rest, reaches the
    // instance through the root, which takes each change and, having told the instance, waits for
    // the next.
    for change in [
        Lifecycle::Background,
        Lifecycle::Foreground,
        Lifecycle::Hurried,
        Lifecycle::Rest {
            away: true,
            on_power: false,
        },
    ] {
        until(
            &mut root,
            "the root waits to hear the app's lifecycle",
            &mut |root: &mut Root| root.lifecycle_waits(),
        );
        assert!(root.tell_lifecycle(change), "the root takes {change:?}");
    }

    // What the host's platform asks of the stack for this device's pushes reaches the instance
    // through the root, and the instance's answers come back to the host: a local account has
    // no server to ask the key of or to register the distributor's address with, and a body the
    // instance cannot unseal shows nothing.
    let key = root.ask_push(PushAskKind::Key);
    let address = root.ask_push(PushAskKind::Address(Some(
        "https://push.example.com/device".to_owned(),
    )));
    let opened = root.ask_push(PushAskKind::Open(be_wasm_stack_api::ReceivedPush::Sealed(
        vec![3; 120],
    )));
    let mut answers = Vec::new();
    until(
        &mut root,
        "the root answers the host's push asks as the instance answered them",
        &mut |root: &mut Root| {
            answers.extend(root.take_push_answers());
            answers.len() == 3
        },
    );
    answers.sort_by_key(|(id, _)| *id);
    assert!(
        matches!(
            answers.as_slice(),
            [
                (k, PushAnswer::Key(Err(no_key))),
                (a, PushAnswer::Done(Err(no_address))),
                (o, PushAnswer::Shown(None)),
            ] if (*k, *a, *o) == (key, address, opened)
                // The instance's refusals, not the root's for reaching none.
                && !no_key.contains("reaches no")
                && !no_address.contains("reaches no")
        ),
        "{answers:?}"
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

    // A live instance spawned in its place: the one before stops, ending its run cleanly, is let
    // go of and dropped, and the new one, opening the account the one before had open, has its
    // settings reach the host.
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
