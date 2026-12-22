use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use be_sdk_api::EditorInstanceId;
use be_sdk_api::Failure;
use be_sdk_api::Fonts;
use be_sdk_api::Hello;
use be_sdk_api::HelloAccepted;
use be_sdk_api::InputBatch;
use be_sdk_api::Opening;
use be_sdk_api::Preferences;
use be_sdk_api::PresentCommit;
use be_sdk_api::ScreenId;
use be_sdk_api::ScreenRequest;
use be_sdk_api::app::exports::Guest;
use be_sdk_api::app::exports::GuestEditor;
use be_sdk_api::debug::debug::guest as debug;
use be_sdk_api::debug::paintings::exports as paintings;
use be_sdk_api::host::guest as host;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::guest::Executor;
use be_sdk_api::ops::guest::LocalFuture;
use be_sdk_api::ops::guest::Oneshot;
use be_sdk_api::ops::guest::Sender;
use be_sdk_api::ops::guest::oneshot;
use be_sdk_api::ops::guest::spawn;
use be_sdk_api::ops::guest::with_parent;
use be_sdk_api::shell::guest as shell;
use be_sdk_api::shell_types::DialogRequest;
use be_sdk_api::shell_types::DragOver;
use be_sdk_api::shell_types::EditorEvent;
use be_sdk_api::shell_types::SurfaceEvent;

use be_wasm_sandbox_api::held::guest::Held;

use crate::asked::{Task, follow};
use crate::editor_session::EditorSession;

pub(crate) type EditorCall = Box<dyn FnOnce(&mut EditorSession)>;

pub(crate) enum Delivery {
    Accepted(HelloAccepted),
    Preferences(Preferences),
    UtcOffset(i32),
    Fonts(Fonts),
    Screens(Vec<ScreenRequest>),
    Configure(u64),
    Input(InputBatch),
    Draw {
        now_micros: u64,
        wall_micros: u64,
        seen: bool,
    },
    Shutdown,
    /// An editor the host opens, whose `Open` follows once what serves it says what it opens as.
    New(EditorInstanceId),
    Open(Opening),
    /// An editor is to open anew: an `Open` follows at once.
    Ended(EditorInstanceId),
    /// Closes an editor, answered once it sent the last of what it had to say.
    Close(EditorInstanceId, Sender<()>),
    /// A call on an editor's session.
    Editor(EditorInstanceId, EditorCall),
    /// A call on the screens, and whether it comes with a frame (`comes_with_frame`).
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "read by the wasm runtime")
    )]
    Call(Box<dyn FnOnce(&mut crate::screens::Screens)>, bool),
    Paintings(Sender<Vec<u8>>),
}

impl Delivery {
    /// Whether the host asks the app for a frame with it, so the app asks none of its own:
    /// input and an action (`run-action`, `node-action`), as be-sdk-app-host's
    /// `AppCall::comes_with_frame` says for every host. Asked again, its
    /// `frame-needed` would reach the host while that frame is in flight and have it ask for
    /// one more after it, an empty frame what comes next then waits behind.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "read by the wasm runtime")
    )]
    pub(crate) fn comes_with_frame(&self) -> bool {
        matches!(self, Self::Input(_) | Self::Call(_, true))
    }

    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Accepted(_) => "an acceptance",
            Self::Preferences(_) => "preferences",
            Self::UtcOffset(_) => "a UTC offset",
            Self::Fonts(_) => "fonts",
            Self::Screens(_) => "screens",
            Self::Configure(_) => "a configure",
            Self::Input(_) => "input",
            Self::Draw { .. } => "a draw request",
            Self::Shutdown => "a shutdown",
            Self::New(_) => "an editor instance",
            Self::Open(_) => "what an editor opens as",
            Self::Ended(_) => "an editor's end",
            Self::Close(..) => "a close",
            Self::Editor(..) => "an editor call",
            Self::Call(..) => "a call",
            Self::Paintings(_) => "a paintings request",
        }
    }
}

#[derive(Default)]
struct Wire {
    inbox: Vec<Delivery>,
    draws: VecDeque<Sender<PresentCommit>>,
    shutdowns: Vec<Sender<()>>,
}

#[derive(Clone, Default)]
pub(crate) struct Shared(Rc<RefCell<Wire>>);

impl Shared {
    pub(crate) fn executor(&self) -> Executor {
        be_sdk_api::editor_app::executor(Exports(self.clone()))
    }

    pub(crate) fn take_inbox(&self) -> Vec<Delivery> {
        std::mem::take(&mut self.0.borrow_mut().inbox)
    }

    fn push(&self, delivery: Delivery) {
        self.0.borrow_mut().inbox.push(delivery);
    }

    fn call(&self, instance: EditorInstanceId, call: impl FnOnce(&mut EditorSession) + 'static) {
        self.push(Delivery::Editor(instance, Box::new(call)));
    }

    fn screens(&self, call: impl FnOnce(&mut crate::screens::Screens) + 'static) {
        self.push(Delivery::Call(Box::new(call), false));
    }

    /// An action on the screens (`run-action`, `node-action`), which comes with a frame.
    fn act(&self, call: impl FnOnce(&mut crate::screens::Screens) + 'static) {
        self.push(Delivery::Call(Box::new(call), true));
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn drawing(&self) -> bool {
        !self.0.borrow().draws.is_empty()
    }

    /// How many of the host's draws wait for a frame.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn draws_asked(&self) -> usize {
        self.0.borrow().draws.len()
    }

    /// Answers the `answers` draws asked first with the frame painted for them (`commit`).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn drawn(&self, commit: PresentCommit, answers: usize) {
        let draws: Vec<_> = {
            let mut held = self.0.borrow_mut();
            let answered = answers.min(held.draws.len());
            held.draws.drain(..answered).collect()
        };
        for draw in draws {
            draw.send(commit.clone());
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn shut_down(&self) {
        let shutdowns = std::mem::take(&mut self.0.borrow_mut().shutdowns);
        for shutdown in shutdowns {
            shutdown.send(());
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn connect(&self, hello: Hello) {
        let wire = self.clone();
        spawn(async move {
            if let Ok(accepted) = host::connect(hello).await {
                wire.push(Delivery::Accepted(accepted));
            }
        });
    }

    pub(crate) fn watch_shell(&self) {
        let wire = self.clone();
        follow::<shell::BlockTypesWatch>(None, move |catalog| {
            wire.screens(move |screens| screens.set_catalog(catalog));
        });
        let wire = self.clone();
        follow::<debug::DebugTemplatesWatch>(None, move |templates| {
            wire.screens(move |screens| screens.set_debug_templates(templates));
        });
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn watch(&self) {
        let wire = self.clone();
        follow::<host::PreferencesWatch>(None, move |preferences| {
            wire.push(Delivery::Preferences(preferences));
        });
        let wire = self.clone();
        follow::<host::UtcOffsetWatch>(None, move |seconds| {
            wire.push(Delivery::UtcOffset(seconds))
        });
        let wire = self.clone();
        follow::<host::FontsWatch>(None, move |fonts| wire.push(Delivery::Fonts(fonts)));
        let wire = self.clone();
        spawn(async move {
            let input = host::Input::new();
            while let Ok(batches) = input.next().await {
                for batch in batches {
                    wire.push(Delivery::Input(batch));
                }
            }
        });
    }
}

struct Exports(Shared);

pub(crate) struct OpenEditor {
    wire: Shared,
    instance: EditorInstanceId,
    /// Holds the editor's grant, and says once it let go of it.
    holding: Task,
    let_go: RefCell<Option<Oneshot<()>>>,
}

impl paintings::Guest for Exports {
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        let (sender, painted) = oneshot();
        self.0.push(Delivery::Paintings(sender));
        Box::pin(async move { painted.await.unwrap_or_default() })
    }
}

impl Guest for Exports {
    type Editor = OpenEditor;

    fn new_editor(&self, _: OpId, instance: EditorInstanceId, grant: String) -> OpenEditor {
        self.0.push(Delivery::New(instance));
        let (holds, let_go) = oneshot::<()>();
        let wire = self.0.clone();
        OpenEditor {
            wire: self.0.clone(),
            instance,
            holding: crate::asked::spawn(async move {
                let _held = holds;
                wire.hold(instance, grant).await;
            }),
            let_go: RefCell::new(Some(let_go)),
        }
    }

    fn screens(&self, screens: Vec<ScreenRequest>) -> LocalFuture<()> {
        self.0.push(Delivery::Screens(screens));
        Box::pin(std::future::ready(()))
    }

    fn describe(&self, on: bool) -> LocalFuture<()> {
        self.0.screens(move |screens| screens.describe(on));
        Box::pin(std::future::ready(()))
    }

    fn run_action(
        &self,
        view: be_sdk_api::ViewRef,
        id: String,
        anchor: Option<be_sdk_api::Rect>,
    ) -> LocalFuture<()> {
        self.0
            .act(move |screens| screens.run_action(view, id, anchor));
        Box::pin(std::future::ready(()))
    }

    fn node_action(
        &self,
        screen: ScreenId,
        request: be_sdk_api::accessibility::ActionRequest,
    ) -> LocalFuture<()> {
        self.0
            .act(move |screens| screens.node_action(screen, request.into()));
        Box::pin(std::future::ready(()))
    }

    fn surface_event(&self, instance: EditorInstanceId, event: SurfaceEvent) -> LocalFuture<()> {
        let wire = &self.0;
        match event {
            SurfaceEvent::Dismiss => wire.call(instance, |session| session.dismiss()),
            SurfaceEvent::StopPresenting => {
                wire.call(instance, |session| session.stop_presenting());
            }
            SurfaceEvent::ChildDetails(child) => {
                wire.call(instance, move |session| session.child_details(child));
            }
            SurfaceEvent::ChildFocused(child) => {
                wire.call(instance, move |session| session.child_focused(child));
            }
            SurfaceEvent::Drag(drag) => {
                let dragged = drag.map(|drag| (drag.view, dragged(&drag)));
                wire.call(instance, move |session| {
                    session.set_drag(dragged.and_then(|(view, dragged)| dragged.map(|d| (view, d))))
                });
            }
        }
        Box::pin(std::future::ready(()))
    }

    fn configure(&self, serial: u64) -> LocalFuture<()> {
        self.0.push(Delivery::Configure(serial));
        Box::pin(std::future::ready(()))
    }

    fn draw(&self, now_micros: u64, wall_micros: u64, seen: bool) -> LocalFuture<PresentCommit> {
        let (sender, drawn) = oneshot();
        self.0.0.borrow_mut().draws.push_back(sender);
        self.0.push(Delivery::Draw {
            now_micros,
            wall_micros,
            seen,
        });
        Box::pin(async move {
            match drawn.await {
                Some(commit) => commit,
                None => std::future::pending().await,
            }
        })
    }

    fn shutdown(&self) -> LocalFuture<()> {
        let (sender, done) = oneshot();
        self.0.0.borrow_mut().shutdowns.push(sender);
        self.0.push(Delivery::Shutdown);
        Box::pin(async move {
            done.await;
        })
    }
}

impl Shared {
    /// Holds the grant `grant` the editor `instance` is served by, and hands its session what
    /// it is told under it, until it is closed: what serves it ends the hold to have it open
    /// anew, as what a new one is answered.
    async fn hold(self, instance: EditorInstanceId, grant: String) {
        let mut opened = false;
        loop {
            let held = Held::new(grant.clone());
            let under = held.op();
            crate::asked::held(instance, under);
            match with_parent(under, shell::opening).await {
                Ok(opening) => {
                    if std::mem::replace(&mut opened, true) {
                        self.push(Delivery::Ended(instance));
                    }
                    self.push(Delivery::Open(opening));
                }
                Err(OpError::Canceled) => continue,
                Err(_) => return,
            }
            let wire = self.clone();
            follow::<shell::ChildStatusesWatch>(Some(instance), move |statuses| {
                wire.call(instance, move |session| {
                    session.set_child_statuses(statuses)
                });
            });
            let wire = self.clone();
            follow::<shell::EditorContextWatch>(Some(instance), move |context| {
                wire.call(instance, move |session| session.set_context(context));
            });
            let events = with_parent(under, shell::EditorEventsWatch::new);
            let ended = loop {
                match events.next().await {
                    Ok(events) => {
                        for event in events {
                            self.happened(under, instance, event);
                        }
                    }
                    Err(error) => break error,
                }
            };
            if ended != OpError::Canceled {
                return;
            }
        }
    }

    /// Hands `event` to the session of `instance`, held as `editor`. One that asks something is
    /// answered once the session did it, which what happens next does not wait for.
    fn happened(&self, editor: OpId, instance: EditorInstanceId, event: EditorEvent) {
        match event {
            EditorEvent::ShowDialog(DialogRequest { block, dialog }) => {
                let block = uuid::Uuid::from_bytes(block);
                self.call(instance, move |session| session.show_dialog(block, dialog));
            }
            EditorEvent::Reveal(at) => {
                self.call(instance, move |session| session.reveal(at));
            }
            EditorEvent::Member(event) => {
                self.call(instance, move |session| session.member(event));
            }
            EditorEvent::Channel(event) => {
                self.call(instance, move |session| session.channel(event));
            }
            EditorEvent::CommitCreation => {
                let (sender, created) = oneshot();
                self.call(instance, move |session| {
                    sender.send(session.commit_creation())
                });
                spawn(async move {
                    let created = created.await.unwrap_or(Err(Failure::Unavailable));
                    // A host that no longer waits for it closed the editor.
                    let _ = with_parent(editor, || shell::creation_committed(created)).await;
                });
            }
            EditorEvent::RegenerateArtifact(settings) => {
                let (sender, regenerated) = oneshot();
                let data = settings.clone();
                self.call(instance, move |session| {
                    session.regenerate_artifact(&data, sender)
                });
                spawn(async move {
                    // Let go of once newer settings take its place, which are answered instead.
                    if let Some(outcome) = regenerated.await {
                        let _ =
                            with_parent(editor, || shell::artifact_regenerated(settings, outcome))
                                .await;
                    }
                });
            }
        }
    }
}

/// What a drag over the editor carries: a block, or files.
fn dragged(drag: &DragOver) -> Option<crate::host::Dragged> {
    use be_sdk_api::clipboard::{Blocks, StoredFiles};
    let blocks = drag.items.iter().find_map(|item| item.decode::<Blocks>());
    let files = drag
        .items
        .iter()
        .find_map(|item| item.decode::<StoredFiles>());
    match (
        blocks.and_then(|blocks| blocks.blocks.into_iter().next()),
        files,
    ) {
        (Some(block), _) => Some(crate::host::Dragged::Block(crate::host::BlockDrag {
            position: drag.pos,
            block_id: block.id,
            block_type: block.block_type,
            dropped: drag.dropped,
            action: drag.action,
        })),
        (None, Some(files)) => Some(crate::host::Dragged::Files(crate::host::FileDrop {
            position: drag.pos,
            files: files
                .files
                .into_iter()
                // A file whose part does not decode is no file the host stored.
                .filter_map(crate::StoredFile::of)
                .collect(),
            dropped: drag.dropped,
        })),
        (None, None) => None,
    }
}

impl GuestEditor for OpenEditor {
    fn on_drop(&self) -> LocalFuture<()> {
        let (sender, closed) = oneshot();
        self.wire.push(Delivery::Close(self.instance, sender));
        let (instance, holding) = (self.instance, self.holding.clone());
        let let_go = self.let_go.take().expect("an editor closes once");
        Box::pin(async move {
            closed.await;
            holding.cancel();
            let_go.await;
            crate::asked::closed(instance);
        })
    }
}
