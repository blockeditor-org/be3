use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::host_services::embed::Call;
use be_sdk_api::ops::FrameHead;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Reply;
use be_sdk_api::ops::Started;
use be_sdk_api::shell_types::{ActionRun, ChildCreation, ShellMessage};
use be_sdk_api::shell_types::{DialogRequest, EditorEvent, SurfaceEvent};
use be_sdk_api::{
    BlockTypeDescriptor, Catalog, ChildId, EditorContext, EditorState, FitArea, FrameChrome,
    FrameReport, HelloAccepted, InputBatch, LayoutCommit, MenuEntry, OpenArtifact, OpenBlock,
    OpenCreation, ScreenId, ScreenRequest, SurfaceFormat, SurfaceSpec, TimedInput, TopBar, View,
    ViewId, ViewTarget, ViewportMetrics,
};
use be_sdk_api::{Opening, OpeningKind};
use be_sdk_app_host::{
    calls::{AppCall, EditorAnswer, EditorCall, EditorHeard, Heard},
    editor_wire::EditorWire,
    wire::Wire,
};
use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{EditorViewContent, LiveEdit, Merge};
use be_sdk_beui::headless::{Adopted, HeadlessApp};
use be_sdk_beui::{
    AppEditor, Artifacts, BeuiRoot, ChildMode, ChildPlacement, ChildStatus, Creation, EditorHost,
    EditorInstanceId, Occluder, OwnedEditor, PeerPresence, ShownPresence,
    ViewChange,
};
use be_wasm_sandbox_api::held::embed::Call as HeldCall;
use beui::native::Document;
use beui::{Input, Key, KeyChord, Modifiers, Pen, PenPhase, PointerButton, Pos2, Rect, Vec2};
use beui_host::native::testing::{FRAME_INTERVAL, Gui, Recording, Snapshots, Target, Wakes};
use std::collections::BTreeMap;
use std::marker::PhantomData;

type Delivered = Box<dyn FnOnce(&mut HeadlessApp) -> Result<(), String>>;

enum Inbound {
    Pushed(Delivered),
    Frames(Vec<Vec<u8>>),
}

impl Inbound {
    fn pushed(deliver: impl FnOnce(&mut HeadlessApp) -> Result<(), String> + 'static) -> Self {
        Self::Pushed(Box::new(deliver))
    }
}

pub type HostCall = Call;

use std::sync::Arc;
use uuid::Uuid;

use crate::ContentStore;
use crate::link::Sent;
use beui_host::native::drive;
use beui_host::native::drive::gestures::{Frames, Gestures};
use beui_paint_snapshot::Snapshot;

mod desk;

const SIZE: Vec2 = Vec2::new(800.0, 600.0);
const HOST_ROUNDS: usize = 8;
const MINIMUM_ZOOM: f32 = 1.0 / 64.0;
/// The deepest the host zooms an editor whose manifest names no `max_zoom`, as be-host does.
const MAXIMUM_ZOOM: f32 = 32.0;

/// The grant the app holds the editor by.
const GRANT: &str = "editor";

/// Whether `frame` is an app's hold of an editor's grant.
fn holds(frame: &[u8]) -> bool {
    matches!(
        FrameHead::of(frame),
        Ok(FrameHead::Start { op, method, .. })
            if HeldCall::accepts(&Started::new(op, None, method, Vec::new()))
    )
}

thread_local! {
    static PICKER: std::cell::RefCell<Option<be_sdk_beui::PickerRequest>> =
        const { std::cell::RefCell::new(None) };
    static SHARED_STORE: std::cell::RefCell<Option<ContentStore>> =
        const { std::cell::RefCell::new(None) };
}

const ADOPTED_EDITOR: [u8; 16] = [0; 16];
const SCREEN: ScreenId = ScreenId(1);

/// A revision preview an editor asked for (`BeuiTest::take_revision_previews`).
pub struct AskedPreview {
    pub block: [u8; 16],
    pub commit: [u8; 32],
    pub reply: Reply<Result<[u8; 16], be_sdk_api::Failure>>,
}

/// Runs an editor headless through the app's own session (`be_sdk::headless`), acting as
/// its host: there is no server or block store, and every call goes over a be-wasm-ops
/// wire encoded as a root and the block stack speak it (be-sdk-app-host's `Wire` and
/// `EditorWire`), so a call the app refuses fails the test.
///
/// It is a `Gui` (beui's `testing::Gui`): gestures (`click`, `drag`, `type_text`, `tap`, ...)
/// are drive's and paint the frames that take them before they return. A click reveals an
/// out-of-view target first and panics when no node has the test id. Input that is no drive
/// gesture (`pen`, `eraser`, `predict`, `host_key`, `host_tap`, `hold_modifiers`) paints its
/// own frame too, unless given inside `in_one_frame`; `step` paints a frame with exactly the
/// events it is given. Whatever the app sends the host is kept for the `take_*` methods;
/// `clear_calls` drops it. Calls such as `set_view` queue what be-host would send; setting the
/// same state on the `EditorHost` directly skips the protocol and is overwritten by the
/// session on the next frame.
pub struct BeuiTest<A: BeuiRoot + AppEditor> {
    app: HeadlessApp,
    /// The editor's own, among those on its store.
    instance: EditorInstanceId,
    kind: Kind,
    host: EditorHost,
    store: ContentStore,
    size: Vec2,
    scale_factor: f32,
    raster: Option<f32>,
    frame: Option<be_sdk_api::FrameSpec>,
    gestures: Gestures,
    steps: Vec<String>,
    frames: Vec<Vec<Input>>,
    /// Whether input is being gathered for `in_one_frame`, so it waits to be painted.
    one_frame: bool,
    inbox: Vec<Inbound>,
    /// The app's wire, as a root holds it.
    wire: Wire,
    /// The editor's wire, as the block stack holds it: the app's calls under its grant.
    editor_wire: EditorWire,
    link: crate::link::Link,
    calls: Vec<ShellMessage>,
    extension_calls: Vec<be_sdk_api::ops::Started>,
    /// The capabilities the app is granted, answered as a host answers them: sound
    /// (`crate::Sound`), as a root grants every app.
    serving: be_wasm_capabilities_host::Serving,
    sound: crate::Sound,
    published: std::collections::HashMap<be_sdk_api::ops::MethodId, Vec<u8>>,
    shown_catalog: Option<Catalog>,
    /// What the editor last said of its views (`layout-commit.views`).
    view_states: BTreeMap<ViewId, be_sdk_api::ViewState>,
    docked: bool,
    /// Whether its placer sizes it to its content (`fit_to_content`).
    fit: bool,
    /// Whether what it last drew sized to its content is a picker's card (`view-size.card`).
    card: bool,
    anchor_space: Option<be_sdk_api::AnchorSpace>,
    /// How the host shows the editor, sent with its screen.
    shown: be_sdk_api::EditorShown,
    docks: Vec<be_sdk_api::DockMessage>,
    output: Option<beui::native::FrameOutput>,
    /// The accessibility tree, kept from what each frame says changed of it.
    tree: beui::native::accessibility_dump::AccessibilityDump,
    shown_window: Option<beui::WindowId>,
    drew: bool,
    /// The last frame left some of its input to the next.
    input_waiting: bool,
    recording: Recording,
    viewport: Option<Viewport>,
    /// The deepest the viewport zooms: the `max_zoom` the app's manifest gives the editor.
    max_zoom: f32,
    children: Vec<ChildPlacement>,
    /// The highest `keyboard-ask` a child placed carried, as `take_keyboard_asks` last read.
    keyboard_ask: u64,
    views_children: Vec<(ViewId, Vec<ChildPlacement>)>,
    occluders: Vec<Occluder>,
    report: Option<FrameReport>,
    window: be_sdk_api::WindowRequests,
    /// What the editor last said of itself (`layout-commit.editors`).
    said: EditorState,
    /// How often it said something of itself or of a view.
    reported: usize,
    /// How far the host draws over the view from each of its edges.
    insets: be_sdk_api::Insets,
    /// What the host says of the editor.
    context: EditorContext,
    exited: bool,
    /// Whether the app closed the editor (`close`).
    closed: bool,
    requests: Vec<(Option<OpId>, Call)>,
    /// Each revision preview the editor holds, by its op, with its block and commit.
    revision_previews: BTreeMap<OpId, ([u8; 16], [u8; 32])>,
    /// Each preview's `opened` the test has not answered yet.
    // Each preview's `opened` with its reply, by op, as the comment above says.
    #[allow(clippy::type_complexity)]
    preview_asks: Vec<(OpId, Reply<Result<[u8; 16], be_sdk_api::Failure>>)>,
    /// The commits of the previews the editor dropped.
    closed_previews: Vec<[u8; 32]>,
    answers: Vec<EditorAnswer>,
    fetches: crate::fetches::Fetches,
    wakes: Arc<Wakes>,
    clock: std::time::Duration,
    desk: Option<desk::Desk>,
    desk_batches: Vec<InputBatch>,
    drawn_screens: Vec<(ScreenId, beui::WindowId)>,
    root: PhantomData<A>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Frame(Uuid),
    Preview(Uuid),
    Creation,
    /// An artifact it keeps made (`BeuiTest::keeping`), given no screen.
    Artifact,
    /// The dialog of an artifact's settings (`BeuiTest::settings`).
    Settings,
    Picker,
    /// The block, and as in `OpenRename` the height its sheet stands at.
    Rename(Uuid, Option<u32>),
    /// The Export dialog of a block (`BeuiTest::export`).
    Export,
    /// An editor opened as a Join member of its block (`BeuiTest::joined`).
    Join(Uuid),
    /// A host component on its block (`BeuiTest::hosting`), given no screen.
    Host(Uuid),
}

thread_local! {
    /// What an Export dialog test opens on (`BeuiTest::export`).
    static EXPORT: std::cell::RefCell<Option<be_sdk_beui::ExportDialogRequest>> =
        const { std::cell::RefCell::new(None) };
}

impl<A: BeuiRoot + AppEditor> BeuiTest<A> {
    pub fn new(editor: OwnedEditor) -> Self {
        let block = editor.block_id();
        Self::open(
            Kind::Frame(block),
            Adopted::Editor(editor, None),
            Vec::new(),
        )
    }

    /// A test of the editor on `block`, with a default `EditorHost` that may edit.
    pub fn editing(block: Uuid) -> Self {
        let host = EditorHost::default();
        host.set_editable(true);
        Self::new(OwnedEditor::new(host, block))
    }

    pub fn with_view(
        editor: OwnedEditor,
        view: impl FnOnce() -> beui::styled::Root + 'static,
    ) -> Self {
        let block = editor.block_id();
        Self::open(
            Kind::Frame(block),
            Adopted::Editor(editor, Some(Box::new(view))),
            Vec::new(),
        )
    }

    /// A test of the editor opened as a Join member of `block` (`opening-kind.join`;
    /// projects/be3/guides/apps/host_services.md, "Host components"): given no content, only the block's
    /// host channel, which `hear_channel` speaks on and `take_block_commands` reads
    /// (`BlockCommand::TellHost`).
    pub fn joined(block: Uuid) -> Self {
        let editor = OwnedEditor::new(EditorHost::default(), block);
        Self::open(Kind::Join(block), Adopted::Editor(editor, None), Vec::new())
    }

    /// A test of the app's host component on `block` (`opening-kind.host`), with an
    /// `EditorHost` that may edit: never given a screen, it runs on each step as be-host runs
    /// it. `hear_member` tells it of its channel's members, and `take_block_commands` reads
    /// what it tells them (`BlockCommand::TellMember`).
    pub fn hosting(block: Uuid) -> Self {
        let host = EditorHost::default();
        host.set_editable(true);
        let editor = OwnedEditor::new(host, block);
        Self::open(Kind::Host(block), Adopted::Editor(editor, None), Vec::new())
    }

    pub fn preview(editor: OwnedEditor) -> Self {
        let block = editor.block_id();
        Self::open(Kind::Preview(block), Adopted::Preview(editor), Vec::new())
    }

    pub fn creation(creation: Creation) -> Self {
        Self::open(Kind::Creation, Adopted::Creation(creation), Vec::new())
    }

    pub fn picker(host: EditorHost, request: be_sdk_beui::PickerRequest) -> Self {
        PICKER.with(|picker| *picker.borrow_mut() = Some(request));
        let editor = OwnedEditor::new(host, Uuid::nil());
        Self::open(Kind::Picker, Adopted::Editor(editor, None), Vec::new())
    }

    pub fn picker_beside<B: BeuiRoot + AppEditor>(
        beside: &BeuiTest<B>,
        host: EditorHost,
        request: be_sdk_beui::PickerRequest,
    ) -> Self {
        SHARED_STORE.with(|shared| *shared.borrow_mut() = Some(beside.store.clone()));
        let mut test = Self::picker(host, request);
        if let Some(catalog) = beside.shown_catalog.clone() {
            test.catalog(catalog);
        }
        test
    }

    /// Another editor run beside `beside`, on the blocks it holds: the same block reopened, or
    /// one it made.
    pub fn new_beside<B: BeuiRoot + AppEditor>(beside: &BeuiTest<B>, editor: OwnedEditor) -> Self {
        SHARED_STORE.with(|shared| *shared.borrow_mut() = Some(beside.store.clone()));
        Self::new(editor)
    }

    pub fn rename_beside<B: BeuiRoot + AppEditor>(
        beside: &BeuiTest<B>,
        host: EditorHost,
        block: Uuid,
        sheet: Option<u32>,
    ) -> Self {
        SHARED_STORE.with(|shared| *shared.borrow_mut() = Some(beside.store.clone()));
        let editor = OwnedEditor::new(host, Uuid::nil());
        let mut test = Self::open(
            Kind::Rename(block, sheet),
            Adopted::Editor(editor, None),
            Vec::new(),
        );
        if let Some(catalog) = beside.shown_catalog.clone() {
            test.catalog(catalog);
        }
        test
    }

    /// A test of the Export dialog `request` opens, as the host runs it in the app of the
    /// source's editor. Hold the source's content (`hold(Some(source), ..)`) before it runs.
    pub fn export(host: EditorHost, request: be_sdk_beui::ExportDialogRequest) -> Self {
        EXPORT.with(|export| *export.borrow_mut() = Some(request));
        let editor = OwnedEditor::new(host, Uuid::nil());
        let mut test = Self::open(Kind::Export, Adopted::Editor(editor, None), Vec::new());
        test.app_catalog();
        test
    }

    /// Tells the instance the catalog the host would: the app's own editors, with what each
    /// exports as (projects/be3/guides/apps/editor.md, "Exporting").
    pub fn app_catalog(&mut self) {
        let manifest =
            be_sdk_manifest::manifest_from_json(A::MANIFEST).expect("the app's manifest parses");
        self.catalog(Catalog {
            types: Vec::new(),
            templates: Vec::new(),
            editors: manifest
                .editors
                .iter()
                .map(|editor| be_sdk_api::EditorDescriptor {
                    editor: editor.id,
                    edits: editor.edits,
                    name: editor.display_name.clone(),
                    icon_codepoint: editor.icon.clone(),
                    extensions: Vec::new(),
                    exporters: editor
                        .exporters
                        .iter()
                        .map(|exporter| be_sdk_api::ExporterDescriptor {
                            name: exporter.name.clone(),
                            label: exporter.label.clone(),
                        })
                        .collect(),
                })
                .collect(),
        });
    }

    /// Opens the root as what keeps the artifact `artifacts` names made with the settings
    /// `data`: never given a screen, it runs on each step as the stack runs it.
    pub fn keeping(artifacts: Artifacts, data: Vec<u8>) -> Self {
        Self::open(Kind::Artifact, Adopted::Artifacts(artifacts), data)
    }

    /// Opens the root as the dialog of the settings `data` of the artifact `artifacts` names. It
    /// has no screen until `show_settings`: which of its opening and its screens comes first
    /// varies.
    pub fn settings(artifacts: Artifacts, data: Vec<u8>) -> Self {
        Self::open(Kind::Settings, Adopted::Artifacts(artifacts), data)
    }

    pub fn show_settings(&mut self) {
        self.show();
    }

    fn open(kind: Kind, adopted: Adopted, data: Vec<u8>) -> Self {
        beui_core::paint_tools::install_paint_tools(Some(std::rc::Rc::new(
            beui_devtools::PaintVerifier::new(),
        )));
        beui::native::fail_unsettled_layout(true);
        beui::native::time_frames(false);
        let host = match &adopted {
            Adopted::Editor(editor, _) | Adopted::Preview(editor) => editor.host(),
            Adopted::Creation(creation) => creation.host().clone(),
            Adopted::Artifacts(artifacts) => artifacts.host().clone(),
        };
        host.set_capabilities(capabilities::<A>());
        let template = match &adopted {
            Adopted::Creation(creation) => creation.template().to_owned(),
            _ => String::new(),
        };
        let artifact = match &adopted {
            Adopted::Artifacts(artifacts) => Some((
                artifacts.block_id(),
                artifacts.source(),
                artifacts.exporter().to_owned(),
            )),
            _ => None,
        };
        let wakes = Arc::new(Wakes::default());
        let woken = Arc::clone(&wakes);
        host.waker().install(move || woken.wake());
        let mut app = HeadlessApp::new("block-ui-test", "block-ui-test", "0");
        let store = SHARED_STORE
            .with(|shared| shared.borrow_mut().take())
            .unwrap_or_else(|| ContentStore::new(host.organization_id()));
        let instance = store.next_instance();
        app.adopt::<A>(instance, adopted);
        let blocks = host.graph();
        let manifest =
            be_sdk_manifest::manifest_from_json(A::MANIFEST).expect("the app's manifest parses");
        let types = manifest.block_types.iter();
        store.runs_under(
            instance,
            host.clone(),
            match kind {
                Kind::Frame(block) | Kind::Preview(block) | Kind::Host(block) => Some(block),
                _ => None,
            },
            types
                .map(|declared| Uuid::from_bytes(declared.content_type()))
                .collect(),
            move |block| blocks.info(block).is_some(),
        );
        let block_type = host.block_type().unwrap_or_default();
        let (account_id, organization_id, client_id) = (
            host.account_id().into_bytes(),
            host.organization_id().into_bytes(),
            host.client_id().into_bytes(),
        );
        let opening_kind = match kind {
            Kind::Frame(block) | Kind::Preview(block) => OpeningKind::Block(OpenBlock {
                block_id: block.into_bytes(),
                block_type: block_type.into_bytes(),
                view_block: host.view_block().map(Uuid::into_bytes),
                page_origin: host.page_origin(),
                host_palette: host.host_palette(),
            }),
            Kind::Join(block) => OpeningKind::Join(be_sdk_api::OpenJoin {
                block_id: block.into_bytes(),
                block_type: block_type.into_bytes(),
                page_origin: host.page_origin(),
                host_palette: host.host_palette(),
            }),
            Kind::Host(block) => OpeningKind::Host(be_sdk_api::OpenHost {
                block_id: block.into_bytes(),
                block_type: block_type.into_bytes(),
            }),
            Kind::Creation => OpeningKind::Creation(OpenCreation {
                template: template.clone(),
            }),
            Kind::Picker => {
                let request = PICKER
                    .with(|picker| picker.borrow_mut().take())
                    .expect("a picker test names what it picks");
                OpeningKind::Picker(be_sdk_api::OpenPicker {
                    filter: request.filter,
                    parent: request.parent.encode(),
                    sheet: request.sheet,
                })
            }
            Kind::Rename(block, sheet) => OpeningKind::Rename(be_sdk_api::OpenRename {
                block_id: block.into_bytes(),
                sheet,
            }),
            Kind::Artifact | Kind::Settings => {
                let (block, source, exporter) = artifact.clone().unwrap_or_default();
                let open = OpenArtifact {
                    block_id: block.into_bytes(),
                    block_type: block_type.into_bytes(),
                    source: source.into_bytes(),
                    exporter,
                };
                match kind {
                    Kind::Settings => OpeningKind::ArtifactSettings(open),
                    _ => OpeningKind::Artifact(open),
                }
            }
            Kind::Export => {
                let request = EXPORT
                    .with(|export| export.borrow_mut().take())
                    .expect("an export test names what it exports");
                OpeningKind::Export(be_sdk_api::OpenExport {
                    block_id: request.source.into_bytes(),
                    block_type: request.source_type.into_bytes(),
                    request: be_sdk_api::ExportRequest {
                        exporter: request.exporter,
                        settings: request.settings,
                    },
                })
            }
        };
        let context = EditorContext {
            editable: host.editable()
                || !matches!(
                    kind,
                    Kind::Frame(_) | Kind::Preview(_) | Kind::Host(_) | Kind::Join(_)
                ),
            artifact: data.clone(),
            ..EditorContext::default()
        };
        let open = Opening {
            instance,
            editor: ADOPTED_EDITOR,
            account_id,
            organization_id,
            client_id,
            settings: Vec::new(),
            offers_share: true,
            kind: opening_kind,
            context: context.clone(),
        };
        let frame = match &kind {
            Kind::Frame(_) | Kind::Join(_) => Some(be_sdk_api::FrameSpec {
                chrome: FrameChrome::Drawn,
                content: None,
                top_bar: TopBar::Hidden,
                dialog: None,
                anchor: None,
                phone: false,
            }),
            Kind::Picker | Kind::Rename(..) => Some(be_sdk_api::FrameSpec {
                chrome: FrameChrome::None,
                content: None,
                top_bar: TopBar::Hidden,
                dialog: None,
                anchor: None,
                phone: false,
            }),
            Kind::Creation | Kind::Export => Some(be_sdk_api::FrameSpec {
                chrome: FrameChrome::None,
                content: None,
                top_bar: TopBar::Hidden,
                dialog: Some(be_sdk_api::DialogFrame {
                    modal: true,
                    ..be_sdk_api::DialogFrame::default()
                }),
                anchor: None,
                phone: false,
            }),
            _ => None,
        };
        let sound = crate::Sound::default();
        let mut test = Self {
            app,
            instance,
            kind,
            host,
            store,
            size: SIZE,
            scale_factor: 1.0,
            raster: None,
            frame,
            steps: Vec::new(),
            gestures: Gestures::default(),
            frames: Vec::new(),
            one_frame: false,
            inbox: Vec::new(),
            wire: Wire::default(),
            editor_wire: EditorWire::new(
                be_sdk_descriptors::EXTENSIONS
                    .iter()
                    .map(|extension| (*extension).to_owned())
                    .collect(),
                |_| true,
            ),
            link: crate::link::Link::new(instance),
            calls: Vec::new(),
            extension_calls: Vec::new(),
            serving: be_wasm_capabilities_host::Serving::new(be_wasm_capabilities_host::Grants {
                audio: Some(std::sync::Arc::new(sound.clone())),
                ..Default::default()
            }),
            sound,
            published: std::collections::HashMap::new(),
            shown_catalog: None,
            view_states: BTreeMap::new(),
            docked: false,
            fit: false,
            card: false,
            anchor_space: None,
            shown: be_sdk_api::EditorShown::default(),
            docks: Vec::new(),
            output: None,
            tree: Default::default(),
            shown_window: None,
            drew: false,
            input_waiting: false,
            recording: Recording::default(),
            insets: Default::default(),
            viewport: None,
            max_zoom: max_zoom::<A>(),
            children: Vec::new(),
            keyboard_ask: 0,
            views_children: Vec::new(),
            occluders: Vec::new(),
            report: None,
            window: be_sdk_api::WindowRequests::default(),
            said: EditorState::default(),
            reported: 0,
            context,
            exited: false,
            closed: false,
            requests: Vec::new(),
            revision_previews: BTreeMap::new(),
            preview_asks: Vec::new(),
            closed_previews: Vec::new(),
            answers: Vec::new(),
            fetches: crate::fetches::Fetches::default(),
            wakes,
            clock: std::time::Duration::ZERO,
            desk: None,
            desk_batches: Vec::new(),
            drawn_screens: Vec::new(),
            root: PhantomData,
        };
        roundtrip(test.app.hello(), "the app's hello");
        let accepted = roundtrip(
            HelloAccepted {
                host_name: "block-ui-test".to_owned(),
                surface: Some(SurfaceSpec {
                    format: SurfaceFormat::Rgba8Unorm,
                    render: true,
                }),
                preferences: be_sdk_api::Preferences::default(),
            },
            "the host's acceptance",
        );
        test.deliver(Inbound::pushed(move |app| app.accept(accepted)));
        test.editor_wire.open(open);
        test.wire.open(test.instance, GRANT.to_owned(), true);
        let frames = test.outbound();
        test.deliver(Inbound::Frames(frames));
        // It holds the editor, and is told what it opens as before its first frame.
        test.hear();
        match kind {
            // A headless editor is given no screen.
            Kind::Host(_) | Kind::Artifact | Kind::Settings => test.run(),
            _ => test.show(),
        }
        test
    }

    fn show(&mut self) {
        self.place();
        self.run();
        // The editor's view has the keyboard, as one a person just opened would: an app holds
        // none until its host gives a view the keyboard (`blur` takes it away).
        self.focus();
        self.run();
    }

    fn deliver(&mut self, inbound: Inbound) {
        let delivered = match inbound {
            Inbound::Pushed(deliver) => deliver(&mut self.app),
            Inbound::Frames(frames) => self.app.deliver(frames),
        };
        if let Err(error) = delivered {
            panic!("the app refused what the host sent: {error}");
        }
    }

    fn place(&mut self) {
        let screens = self.screens();
        self.wire.send([AppCall::Screens(screens)]);
        self.send();
    }

    /// The screens the editor is asked for: the desk's, or its one view.
    fn screens(&self) -> Vec<ScreenRequest> {
        let shown = self.view();
        let raster = self.raster.unwrap_or(self.scale_factor);
        let metrics = ViewportMetrics {
            logical: be_sdk_api::Vec2 {
                x: self.size.x,
                y: self.size.y,
            },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: (self.size.x * raster).round() as u32,
            pixel_height: (self.size.y * raster).round() as u32,
            scale_factor: self.scale_factor,
            raster,
        };
        self.desk_requests().unwrap_or_else(|| {
            vec![ScreenRequest {
                screen: SCREEN,
                instance: self.instance,
                view: shown.id,
                placement: shown.placement,
                metrics,
                frame: self.frame,
                windows: false,
                host_place: None,
                origin: None,
                docked: self.docked,
                anchor_space: self.anchor_space,
                fit: self.fit,
                shown: self.shown,
                insets: self.insets,
            }]
        })
    }

    /// Hands the editor the part of its world the host's camera shows, with its screen asked
    /// for again: what goes to it next, held for the frame it comes with.
    fn reframed(&mut self, view: Rect, scale: f32) -> Inbound {
        self.shown.view_frame = Some(be_sdk_api::ViewFrame { view, scale });
        let screens = self.screens();
        self.wire.send([AppCall::Screens(screens)]);
        Inbound::Frames(self.outbound())
    }

    pub fn block_id(&self) -> Option<Uuid> {
        match self.kind {
            Kind::Frame(block) | Kind::Preview(block) | Kind::Join(block) | Kind::Host(block) => {
                Some(block)
            }
            Kind::Creation
            | Kind::Artifact
            | Kind::Settings
            | Kind::Picker
            | Kind::Rename(..)
            | Kind::Export => None,
        }
    }

    pub fn host(&self) -> &EditorHost {
        &self.host
    }

    pub fn store(&self) -> ContentStore {
        self.store.clone()
    }

    /// Gives the host a block's content: `None` for the editor's own, `Some(id)` for a block
    /// it reads with `content_of`, handed over only once the editor asks for it.
    pub fn hold<C: LiveEdit + Merge + Clone + Default>(&mut self, block: Option<Uuid>, content: C) {
        self.store.hold(block, content);
    }

    /// Like `hold`, with the content's parts after its first kept, for a type that loads only
    /// its first part and reads the rest by range.
    pub fn hold_parts<C: LiveEdit + Merge + Clone + Default>(
        &mut self,
        block: Option<Uuid>,
        content: C,
    ) {
        self.store.hold_parts(block, content);
    }

    /// The view block `block` as kept, once the editor sent what it held back to send later (where
    /// it is scrolled to, say), as a host has it do before it closes or goes to the background.
    pub fn kept_view(&mut self, block: Option<Uuid>) -> EditorViewContent {
        self.deliver(Inbound::pushed(|app| app.put_away()));
        self.run();
        self.content(block)
    }

    pub fn content<C: LiveEdit + Merge + Clone + Default>(&self, block: Option<Uuid>) -> C {
        self.store.content(block)
    }

    pub fn applied(&self, block: Option<Uuid>) -> u64 {
        self.store.applied(block)
    }

    pub fn holds(&self, block: Option<Uuid>) -> bool {
        self.store.holds(block)
    }

    /// An edit arriving from someone else.
    pub fn edit<C: LiveEdit + Merge + Clone + Default>(
        &mut self,
        block: Option<Uuid>,
        operation: &C::Op,
    ) {
        self.store.edit::<C>(block, operation);
        self.run();
    }

    /// The content written of the blocks made with some and of those replaced, in order.
    pub fn written(&self) -> Vec<crate::WrittenBlock> {
        self.store.written()
    }

    /// Asks the artifact instance to make its artifact again from `data`, its settings as the
    /// host applied them, as be-host does on Apply and Regenerate.
    pub fn regenerate(&mut self, data: Vec<u8>) {
        self.tell(vec![EditorEvent::RegenerateArtifact(data)]);
        self.run();
    }

    /// What the editor answered of what the host asked it (`regenerate`).
    pub fn take_answers(&mut self) -> Vec<EditorAnswer> {
        std::mem::take(&mut self.answers)
    }

    pub fn with_top_bar(self, closable: bool) -> Self {
        self.with_bar(closable, TopBar::Shown, false)
    }

    pub fn without_top_bar(self) -> Self {
        self.with_bar(false, TopBar::Hidden, false)
    }

    /// In a phone's layout, pressed with a finger.
    pub fn on_phone(mut self) -> Self {
        self.main_pointer(be_sdk_api::MainPointer::Coarse);
        self.with_bar(false, TopBar::Hidden, true)
    }

    pub fn in_tab(mut self, tab: Option<Rect>) -> Self {
        let frame = self.frame.get_or_insert_with(Default::default);
        frame.anchor = tab;
        self.place();
        self.run();
        self
    }

    fn with_bar(mut self, closable: bool, top_bar: TopBar, phone: bool) -> Self {
        self.frame = Some(be_sdk_api::FrameSpec {
            chrome: FrameChrome::Drawn,
            content: closable.then_some(Rect::from_min_size(Pos2::ZERO, self.size)),
            top_bar,
            dialog: None,
            anchor: None,
            phone,
        });
        self.place();
        self.run();
        self
    }

    fn main_view(&self) -> &be_sdk_api::ViewState {
        static NOTHING: be_sdk_api::ViewState = be_sdk_api::ViewState {
            actions: Vec::new(),
            menu: Vec::new(),
        };
        self.view_states.get(&ViewId::MAIN).unwrap_or(&NOTHING)
    }

    pub fn menu(&self) -> &[MenuEntry] {
        &self.main_view().menu
    }

    /// The action the menu names `id`, as the menu shows it.
    pub fn menu_entry(&self, id: &str) -> be_sdk_api::Action {
        let view = self.main_view();
        let named = MenuEntry::action(&view.menu, id)
            .unwrap_or_else(|| panic!("the menu offers no {id:?}"));
        let mut action = action_of(view, id);
        if let Some(label) = &named.label {
            action.label.clone_from(label);
        }
        action
    }

    pub fn menu_ids(&self) -> Vec<String> {
        fn collect(entries: &[MenuEntry], ids: &mut Vec<String>) {
            for entry in entries {
                match entry {
                    MenuEntry::Action(action) => ids.push(action.id.clone()),
                    MenuEntry::Submenu(submenu) => {
                        ids.push(submenu.id.clone());
                        collect(&submenu.entries, ids);
                    }
                    MenuEntry::Separator => {}
                }
            }
        }
        let mut ids = Vec::new();
        collect(self.menu(), &mut ids);
        ids
    }

    pub fn pick_menu(&mut self, id: &str) {
        self.menu_entry(id);
        self.run_action(id);
    }

    pub fn set_chrome(&mut self, drawn: bool) {
        let frame = self
            .frame
            .as_mut()
            .expect("only an editor's frame has chrome");
        frame.chrome = match drawn {
            true => FrameChrome::Drawn,
            false => FrameChrome::None,
        };
        self.place();
        self.run();
    }

    pub fn dismiss(&mut self) {
        self.surface(SurfaceEvent::Dismiss);
        self.run();
    }

    pub fn set_dialog(&mut self, dialog: be_sdk_api::DialogFrame) {
        if let Some(frame) = &mut self.frame {
            frame.dialog = Some(dialog);
        }
        self.place();
        self.run();
    }

    /// What the editor last said of itself.
    pub fn said(&self) -> &EditorState {
        &self.said
    }

    /// Places the editor sized to its content, as a picker is, in the room it has.
    pub fn fit_to_content(&mut self) {
        self.fit = true;
        self.place();
        self.run();
    }

    /// Whether the picker, sized to its content, shows a card its placer frames.
    pub fn card(&self) -> bool {
        self.card
    }

    /// How often the editor said something of itself or of a view since the last call.
    pub fn take_reported(&mut self) -> usize {
        std::mem::take(&mut self.reported)
    }

    /// Changes what the host says of the editor, as be-host does.
    fn change_context(&mut self, change: impl FnOnce(&mut EditorContext)) {
        change(&mut self.context);
        self.editor_wire
            .call(EditorCall::Context(Box::new(self.context.clone())));
        self.send();
    }

    pub fn take_dialog_closes(&mut self) -> Vec<be_sdk_api::DialogAnswer> {
        self.take_shell_messages(|call| match call {
            ShellMessage::CloseDialog(answer) => Some(*answer),
            _ => None,
        })
    }

    /// The child the host gives the keyboard since the last call, as it hears the editor's
    /// asks: the one whose placement carries the highest `keyboard-ask` above every one heard
    /// before, if any.
    pub fn take_keyboard_asks(&mut self) -> Vec<ChildId> {
        let placed = self
            .children
            .iter()
            .chain(self.views_children.iter().flat_map(|(_, placed)| placed));
        let asked = placed
            .filter(|placement| placement.keyboard_ask > self.keyboard_ask)
            .max_by_key(|placement| placement.keyboard_ask)
            .map(|placement| (placement.child, placement.keyboard_ask));
        let Some((child, ask)) = asked else {
            return Vec::new();
        };
        self.keyboard_ask = ask;
        vec![child]
    }

    pub fn take_child_closes(&mut self) -> Vec<ChildId> {
        self.take_shell_messages(|call| match call {
            ShellMessage::CloseChild(child) => Some(*child),
            _ => None,
        })
    }

    pub fn take_child_dismissals(&mut self) -> Vec<ChildId> {
        self.take_shell_messages(|call| match call {
            ShellMessage::DismissChild(child) => Some(*child),
            _ => None,
        })
    }

    /// The host asks for the details of `child`, from the child's bar.
    pub fn child_details(&mut self, child: ChildId) {
        self.surface(SurfaceEvent::ChildDetails(child));
    }

    pub fn set_view(&mut self, view: Rect, scale: f32) {
        let rect = self.rect();
        let band = self.band(rect);
        if let Some(viewport) = &mut self.viewport {
            viewport.show(view, scale, band, rect.min);
        }
        let reframed = self.reframed(view, scale);
        self.inbox.push(reframed);
    }

    /// Zooms the editor's view about its middle as a pinch does, read with the next frame.
    pub fn pinch_view(&mut self, factor: f32) {
        let rect = self.rect();
        let middle = self.band(rect).center();
        self.pinch_view_at(factor, middle);
    }

    fn pinch_view_at(&mut self, factor: f32, at: Pos2) {
        let at = Pos2::ZERO + (at - self.rect().min);
        self.viewport
            .as_mut()
            .expect("only an editor in a viewport has a view to zoom")
            .pinches
            .push((factor, at));
    }

    pub fn drag_block(&mut self, position: Pos2, block_id: Uuid, block_type: Uuid, dropped: bool) {
        self.drag_block_as(
            position,
            block_id,
            block_type,
            dropped,
            be_sdk_api::DropAction::Move,
        );
    }

    /// Drags a block over the editor as the host does, with `action` the
    /// modifiers held picked.
    pub fn drag_block_as(
        &mut self,
        position: Pos2,
        block_id: Uuid,
        block_type: Uuid,
        dropped: bool,
        action: be_sdk_api::DropAction,
    ) {
        let blocks = be_sdk_api::clipboard::Blocks {
            blocks: vec![be_sdk_api::clipboard::ClipBlock {
                id: block_id,
                organization: None,
                block_type,
                title: String::new(),
            }],
        };
        let items = vec![be_sdk_api::clipboard::ClipFormat::to_item(&blocks)];
        self.drag_items(position, items, dropped, action);
    }

    /// Drags `items`, a clip as another editor drags out of itself, over the editor as the
    /// host does, with `action` the modifiers held picked.
    pub fn drag_items(
        &mut self,
        position: Pos2,
        items: Vec<be_sdk_api::ClipItem>,
        dropped: bool,
        action: be_sdk_api::DropAction,
    ) {
        let drag = be_sdk_api::shell_types::DragOver {
            view: self.view().id,
            pos: position,
            items: Some(items),
            action,
            dropped,
            own: false,
        };
        self.surface(SurfaceEvent::Drag(Some(drag)));
    }

    /// What the editor began to drag out of itself since the last call, or took back (none).
    pub fn take_drags(&mut self) -> Vec<Option<be_sdk_api::shell_types::DragStart>> {
        self.take_shell_messages(|call| match call {
            ShellMessage::Drag(start) => Some(start.clone()),
            _ => None,
        })
    }

    /// Where the editor put what was dropped on it since the last call, or that it did not take
    /// it (none).
    pub fn take_drops(&mut self) -> Vec<Option<Rect>> {
        self.take_shell_messages(|call| match call {
            ShellMessage::Dropped(put) => Some(*put),
            _ => None,
        })
    }

    /// Carries what the editor dragged out of itself over it, as the host does.
    pub fn drag_own(&mut self, position: Pos2, dropped: bool) {
        let drag = be_sdk_api::shell_types::DragOver {
            view: self.view().id,
            pos: position,
            items: None,
            action: be_sdk_api::DropAction::Move,
            dropped,
            own: true,
        };
        self.surface(SurfaceEvent::Drag(Some(drag)));
        if dropped {
            self.drag_ended(true);
        }
    }

    /// Ends the drag of what the editor dragged out of itself, as the host does once it was put
    /// down or, `taken`, landed on another editor.
    pub fn drag_ended(&mut self, taken: bool) {
        self.surface(SurfaceEvent::DragEnded { taken });
    }

    /// Drags `files`, each a name and its bytes, over the editor as the host does with files
    /// dragged in from outside its window, each stored as a part (`ContentStore::store_dropped`).
    pub fn drag_files(&mut self, position: Pos2, files: &[(&str, &[u8])], dropped: bool) {
        let files = be_sdk_api::clipboard::StoredFiles {
            files: files
                .iter()
                .map(|(name, data)| be_sdk_api::clipboard::StoredFile {
                    name: (*name).to_owned(),
                    size: data.len() as u64,
                    picture: be_lib_picture_size::picture_size(data),
                    stored: be_sdk_api::ops::encode(&self.store.store_dropped(data)),
                })
                .collect(),
        };
        let drag = be_sdk_api::shell_types::DragOver {
            view: self.view().id,
            pos: position,
            items: Some(vec![be_sdk_api::clipboard::ClipFormat::to_item(&files)]),
            action: be_sdk_api::DropAction::Copy,
            dropped,
            own: false,
        };
        self.surface(SurfaceEvent::Drag(Some(drag)));
    }

    /// Lays the view out as if its points sat at `origin` in the host, unscaled, so what it
    /// anchors reaches the host there.
    pub fn at_host_origin(mut self, origin: Pos2) -> Self {
        self.anchor_space = Some(be_sdk_api::AnchorSpace {
            to_host: be_sdk_api::HostTransform {
                origin,
                scale: Vec2::splat(1.0),
            },
            bounds: Rect::from_min_size(Pos2::ZERO, Vec2::splat(4096.0)),
        });
        self.place();
        self.run();
        self
    }

    /// Has the host draw over the view's edges as far in as `over` says, as a phone's bars float
    /// over a page.
    pub fn beneath(mut self, over: beui::Sides) -> Self {
        self.insets = be_sdk_api::Insets {
            left: over.left,
            top: over.top,
            right: over.right,
            bottom: over.bottom,
        };
        self.place();
        self.run();
        self
    }

    pub fn docked(mut self) -> Self {
        self.docked = true;
        self.place();
        self.run();
        self
    }

    pub fn take_dock_messages(&mut self) -> Vec<be_sdk_api::DockMessage> {
        std::mem::take(&mut self.docks)
    }

    pub fn receive_dock_updates(&mut self, updates: Vec<be_sdk_api::DockUpdate>) {
        self.host.receive_dock_updates(updates);
        self.run();
    }

    pub fn with_size(mut self, size: Vec2) -> Self {
        self.set_size(size);
        self
    }

    /// Gives the editor's window this size in points, as the host does when its frame or
    /// window changes size. One the shape of a phone, upright or on its side, is pressed with a
    /// finger.
    pub fn set_size(&mut self, size: Vec2) {
        let phone = |size: Vec2| {
            let (short, long) = (size.x.min(size.y), size.x.max(size.y));
            let least = if size.y > size.x { 1.5 } else { 2.0 };
            (340.0..480.0).contains(&short) && long > least * short
        };
        let before = std::mem::replace(&mut self.size, size);
        match (phone(before), phone(size)) {
            (false, true) => self.main_pointer(be_sdk_api::MainPointer::Coarse),
            (true, false) => self.main_pointer(be_sdk_api::MainPointer::Fine),
            _ => {}
        }
        self.place();
        self.run();
    }

    pub fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self.place();
        self.run();
        self
    }

    pub fn set_raster(&mut self, raster: f32) {
        self.raster = Some(raster);
        self.place();
        self.run();
    }

    pub fn block_types(&mut self, descriptors: Vec<BlockTypeDescriptor>) {
        self.catalog(Catalog {
            types: descriptors,
            templates: Vec::new(),
            editors: Vec::new(),
        });
    }

    pub fn catalog(&mut self, catalog: Catalog) {
        self.shown_catalog = Some(catalog.clone());
        self.wire.send([AppCall::BlockTypes(catalog)]);
        let frames = self.outbound();
        self.inbox.push(Inbound::Frames(frames));
        self.run();
    }

    /// Closes the editor, as its host does once nothing shows it: the app says what it has left to
    /// say of it first, which the test then has heard.
    pub fn close(mut self) -> Self {
        self.wire.close(self.instance);
        while !self.closed {
            let frames = self.outbound();
            assert!(!frames.is_empty(), "the app never closes the editor");
            self.deliver(Inbound::Frames(frames));
            // Its answer comes once it took that in.
            self.deliver(Inbound::Frames(Vec::new()));
            self.hear();
        }
        self
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    /// For a benchmark: from here on its frames are timed and their painting is not checked against
    /// painting from scratch, which costs a frame many times what it does itself.
    pub fn timed(self) -> Self {
        beui_core::paint_tools::install_paint_tools(None);
        beui::native::time_frames(true);
        self
    }

    pub fn in_viewport(mut self) -> Self {
        self.viewport = Some(Viewport::new(self.max_zoom));
        self.run();
        self
    }

    pub fn in_moved_viewport(mut self, zoom: f32, pan: Vec2) -> Self {
        self.viewport = Some(Viewport {
            zoom,
            pan,
            moved: true,
            ..Viewport::new(self.max_zoom)
        });
        self.run();
        self
    }

    /// How many presses the editor gave its host to pan the view with (`Editor::pan_drag`), which
    /// this only counts: what the pointer does after that is the host's.
    pub fn pan_drags(&self) -> usize {
        self.viewport.as_ref().map_or(0, |held| held.pan_drags)
    }

    pub fn wants_another_frame(&self) -> bool {
        self.output.as_ref().is_some_and(|output| {
            self.shown_changed() || output.repaint_after < std::time::Duration::MAX
        })
    }

    pub fn drawn(&self) -> Option<&beui::native::WindowOutput> {
        self.shown_output().filter(|_| self.drew)
    }

    fn shown_output(&self) -> Option<&beui::native::WindowOutput> {
        self.output.as_ref()?.window(self.shown_window?)
    }

    fn shown_changed(&self) -> bool {
        self.shown_output().is_some_and(|shown| shown.changed)
    }

    pub fn children(&self) -> &[ChildPlacement] {
        &self.children
    }

    pub fn occluders(&self) -> &[Occluder] {
        &self.occluders
    }

    fn band(&self, rect: Rect) -> Rect {
        self.content_rect()
            .filter(|content| content.is_positive())
            .unwrap_or(rect)
    }

    pub fn content_rect(&self) -> Option<Rect> {
        let report = self.report.as_ref()?;
        Some(report.content?.inside(self.rect()))
    }

    pub fn presence_visible(&mut self, visible: bool) {
        self.change_context(|context| context.presence = visible);
        self.run();
    }

    /// Tells the editor whether this device hosts its block, as be-host does
    /// (`editor-context.hosting`).
    pub fn set_hosting(&mut self, hosting: be_sdk_api::blocks::HostingHere) {
        self.change_context(|context| context.hosting = hosting);
        self.run();
    }

    /// Tells a Join editor (`BeuiTest::joined`) of its block's host channel, as be-host does
    /// (`editor-event.channel`).
    pub fn hear_channel(&mut self, event: be_sdk_api::blocks::ChannelEvent) {
        self.tell(vec![EditorEvent::Channel(event)]);
        self.run();
    }

    /// Tells a host component (`BeuiTest::hosting`) that a member of its block's host channel
    /// came, spoke or went, as be-host does (`editor-event.member`).
    pub fn hear_member(&mut self, event: be_sdk_api::blocks::MemberEvent) {
        self.tell(vec![EditorEvent::Member(event)]);
        self.run();
    }

    /// Tells the editor its embed was resized to `size`, as the host does when a person
    /// resizes the embed in the block that holds it (`Editor::resized`). The window keeps
    /// its size, which `set_size` changes.
    pub fn resize_embed(&mut self, size: Vec2) {
        let size = be_sdk_api::Vec2 {
            x: size.x,
            y: size.y,
        };
        self.shown.size = Some(size);
        self.place();
        self.run();
    }

    /// Has the host show the editor on a canvas, as the root shows a child in a world its placer
    /// pans (`editor-shown.on-canvas`).
    pub fn lay_on_canvas(&mut self) {
        self.shown.on_canvas = true;
        self.place();
        self.run();
    }

    pub fn set_histories(
        &mut self,
        states: impl IntoIterator<Item = (Uuid, be_sdk_beui::BlockHistory)>,
    ) {
        for (block, history) in states {
            self.link
                .offer_history(block, &crate::link::history(history));
        }
    }

    /// The state of an artifact block the editor watches (`EditorHost::watch_artifacts`).
    pub fn set_artifact(&mut self, block: Uuid, state: Option<be_sdk_api::ArtifactState>) {
        self.link.offer_artifact(block, state);
    }

    /// Each block watch the editor holds open, by its op, with what it follows.
    #[cfg(test)]
    pub(crate) fn block_watches(
        &self,
    ) -> Vec<(be_sdk_api::ops::OpId, be_sdk_app_host::blocks::Subject)> {
        self.link.watching()
    }

    pub fn set_version_status(&mut self, status: be_sdk_beui::VersionStatus) {
        self.block_id()
            .expect("a version status is about the editor's own block");
        self.link.offer_version(&status);
    }

    /// Answers the editor's watch of who may view its block (`Editor::members`), as be-host
    /// answers it from the contacts' cards and the server.
    pub fn set_members(&mut self, members: Vec<be_sdk_beui::BlockMember>) {
        self.block_id()
            .expect("the members are of the editor's own block");
        self.link.offer_members(Ok(members
            .into_iter()
            .map(|member| be_sdk_api::BlockMember {
                account: member.account.into_bytes(),
                name: member.name,
                verified: member.verified,
            })
            .collect()));
    }

    pub fn set_peers(&mut self, block: Option<Uuid>, peers: Vec<PeerPresence>) {
        self.store.set_presence(
            block,
            peers
                .into_iter()
                .map(|peer| (peer.client, peer.kind, peer.value))
                .collect(),
        );
    }

    pub fn receive_from_peer<M: be_sdk_beui::be_block_content::presence::ChannelKind>(
        &mut self,
        from: u64,
        message: &M,
    ) {
        self.block_id()
            .expect("this editor has no block of its own to hear peers on");
        self.store
            .receive_from_peer(None, from, M::ID, message.encoded());
    }

    /// Has the host say what the device's main pointer is.
    pub fn main_pointer(&mut self, pointer: be_sdk_api::MainPointer) {
        let preferences = self.document().preferences().current();
        self.set_preferences(be_sdk_api::Preferences {
            pointer,
            ..preferences
        });
    }

    pub fn set_preferences(&mut self, preferences: be_sdk_api::Preferences) {
        let preferences = roundtrip(preferences, "the host's preferences");
        self.inbox
            .push(Inbound::pushed(move |app| app.set_preferences(preferences)));
    }

    pub fn set_watched<W: be_sdk_api::Watched>(&mut self, value: &W::Value) {
        let value = be_sdk_api::ops::encode(value);
        self.editor_wire.call(EditorCall::Watched {
            open: W::OPEN,
            value: Arc::new(value.clone()),
        });
        self.published.insert(W::OPEN, value);
        self.send();
    }

    pub fn watches<W: be_sdk_api::Watched>(&self) -> bool {
        self.editor_wire.watching_published(W::OPEN)
    }

    pub fn answer<T: be_wasm_schema::Encode>(&mut self, reply: Reply<T>, answer: T) {
        let (op, outcome) = reply.answer(&answer);
        self.editor_wire.answer(op, outcome);
        self.send();
    }

    /// Tells the editor of each child of its view, as `report` leaves what an available one is
    /// told of.
    pub fn report_children(&mut self, report: impl Fn(&ChildPlacement, &mut ChildStatus)) {
        let view = self.view().id;
        let statuses = self
            .children
            .iter()
            .map(|placement| {
                let mut status = available_status(self.instance, view, placement);
                report(placement, &mut status);
                status
            })
            .collect();
        self.editor_wire.call(EditorCall::ChildStatuses(statuses));
        self.send();
    }

    pub fn available_children(&mut self) {
        self.report_children(|_, _| {});
    }

    pub fn every_child(&self) -> Vec<ChildPlacement> {
        self.views_children
            .iter()
            .flat_map(|(_, children)| children.iter().cloned())
            .collect()
    }

    pub fn report_child(&mut self, child: ChildId, change: impl FnOnce(&mut ChildStatus)) {
        let (view, placement) = self
            .views_children
            .iter()
            .find_map(|(view, children)| {
                children
                    .iter()
                    .find(|placement| placement.child == child)
                    .map(|placement| (*view, placement))
            })
            .expect("the editor placed the child to report on");
        let mut status = available_status(self.instance, view, placement);
        change(&mut status);
        self.editor_wire
            .call(EditorCall::ChildStatuses(vec![status]));
        self.send();
    }

    /// Paints a frame with exactly these events, ignoring what gestures queued, and the frames
    /// after it that take in what it left to them, as of a long text typed at once.
    pub fn step(&mut self, events: Vec<Input>) {
        self.paint_frame(events);
        while self.input_waiting {
            self.paint_frame(Vec::new());
        }
    }

    fn paint_frame(&mut self, events: Vec<Input>) {
        self.store.tick(self.clock.as_millis() as u64);
        let mut inbox = std::mem::take(&mut self.inbox);
        self.answer_wire();
        let frames = self.outbound();
        if !frames.is_empty() {
            inbox.push(Inbound::Frames(frames));
        }
        let rect = self.rect();
        let band = self.band(rect);
        let intrinsic = self.intrinsic_size();
        if let Some((view, scale)) = self
            .viewport
            .as_mut()
            .and_then(|viewport| viewport.place(band, rect.min, intrinsic))
        {
            inbox.push(self.reframed(view, scale));
        }
        self.clock += FRAME_INTERVAL;
        if !events.is_empty() {
            let now = self.clock.as_micros() as u64;
            let events = events
                .into_iter()
                .map(|input| {
                    let sampled = matches!(
                        input,
                        Input::PointerMoved(_)
                            | Input::PointerButton { .. }
                            | Input::Touch { .. }
                            | Input::Pen { .. }
                    );
                    TimedInput {
                        input,
                        time_micros: sampled.then_some(now),
                        over: None,
                    }
                })
                .collect();
            let batch = roundtrip(
                InputBatch {
                    screen: SCREEN,
                    every_sample: false,
                    events,
                    dismissed: Vec::new(),
                },
                "the host's input",
            );
            inbox.push(Inbound::pushed(move |app| app.input(batch)));
        }
        for batch in std::mem::take(&mut self.desk_batches) {
            let batch = roundtrip(batch, "the host's input");
            inbox.push(Inbound::pushed(move |app| app.input(batch)));
        }
        let now_micros = self.clock.as_micros() as u64;
        let wall_micros = (beui_core::timer::TEST_WALL_CLOCK + self.clock).as_micros() as u64;
        inbox.push(Inbound::pushed(move |app| {
            app.draw_frame(now_micros, wall_micros)
        }));
        for message in inbox {
            self.deliver(message);
        }
        self.hear();
        let drawn = self.app.draw();
        self.input_waiting = drawn.as_ref().is_some_and(|drawn| drawn.input_waiting);
        let drawn = drawn.and_then(|drawn| {
            self.tree.follow(&drawn.output);
            self.drawn_screens = drawn
                .windows
                .iter()
                .map(|(placement, window)| (placement.screen, *window))
                .collect();
            let window = drawn
                .windows
                .iter()
                .find(|(placement, _)| placement.screen == SCREEN)
                .map(|(_, window)| *window)?;
            Some((drawn.output, window))
        });
        self.drew = drawn.is_some();
        if let Some((output, window)) = drawn {
            self.output = Some(output);
            self.shown_window = Some(window);
        }
        self.desk_escaped();
        if let Some(commit) = self.app.outbound() {
            self.committed(roundtrip(commit, "the app's frame"));
        }
        self.hear();
        let intrinsic = self.intrinsic_size();
        let band = self.band(rect);
        let drawn = self
            .frame
            .is_none_or(|frame| frame.chrome == FrameChrome::Drawn);
        let placed = self.viewport.as_mut().and_then(|viewport| {
            viewport.settle(&mut self.calls, band, rect.min, intrinsic, drawn);
            viewport.place(band, rect.min, intrinsic)
        });
        if let Some((view, scale)) = placed {
            let framed = self.reframed(view, scale);
            self.inbox.push(framed);
        }
    }

    fn committed(&mut self, commit: LayoutCommit) {
        if let Some(size) = commit.sizes.last() {
            self.card = size.card;
        }
        self.docks.extend(commit.docks);
        self.reported += commit.editors.len() + commit.views.len();
        for report in commit.editors {
            self.said = report.state;
        }
        for report in commit.views {
            self.view_states.insert(report.view, report.state);
        }
        let view = self.view().id;
        let asked = commit.window_requests;
        let reports = commit.reports.clone();
        for placements in &commit.children {
            self.views_children
                .retain(|(held, _)| *held != placements.view);
            self.views_children
                .push((placements.view, placements.children.clone()));
        }
        if let Some(placements) = commit
            .children
            .into_iter()
            .rfind(|placements| placements.view == view)
        {
            let hidden = |placement: &ChildPlacement| placement.mode == ChildMode::Hidden;
            self.occluders = placements
                .occluders
                .into_iter()
                .map(|occluder| Occluder {
                    after: placements.children
                        [..(occluder.after as usize).min(placements.children.len())]
                        .iter()
                        .filter(|placement| !hidden(placement))
                        .count() as u32,
                    ..occluder
                })
                .collect();
            self.children = placements
                .children
                .into_iter()
                .filter(|placement| !hidden(placement))
                .collect();
        }
        if let Some(report) = commit
            .reports
            .into_iter()
            .find(|report| report.screen == SCREEN)
        {
            self.report = Some(report);
        }
        self.desk_intercepts(&commit.windows);
        if let Some(window) = commit
            .windows
            .into_iter()
            .find(|window| window.screen == SCREEN)
            .filter(|_| self.view().is_main())
        {
            self.window = window.window;
        }
        self.desk_asked(asked, &reports);
    }

    /// Tells the editor what the person did with it (`app.surface-event`), with the next frame.
    fn surface(&mut self, event: SurfaceEvent) {
        self.wire.send([AppCall::Surface(self.instance, event)]);
        self.send();
    }

    /// Tells the editor `events` (`editor-events-watch`), with the next frame.
    fn tell(&mut self, events: Vec<EditorEvent>) {
        let told = self.told(events);
        self.inbox.push(told);
    }

    /// What tells the editor `events` (`editor-events-watch`).
    fn told(&mut self, events: Vec<EditorEvent>) -> Inbound {
        for event in events {
            self.editor_wire.event(event);
        }
        Inbound::Frames(self.outbound())
    }

    /// Sends what the wire holds for the editor with the next frame.
    fn send(&mut self) {
        let frames = self.outbound();
        self.inbox.push(Inbound::Frames(frames));
    }

    /// Takes what the editor sent: the wire answers what is its own, and hands the rest here.
    fn hear(&mut self) {
        let mut heard = Vec::new();
        let mut told = Vec::new();
        // The test grants the editor itself. The app's other calls of what a host answers at the
        // app's end (its capabilities) are answered there, those under the editor among them.
        let (held, frames): (Vec<_>, Vec<_>) =
            (self.app.take_frames().into_iter()).partition(|frame| holds(frame));
        for frame in held.into_iter().chain(self.serving.route(frames)) {
            match self.is_of_editor(&frame) {
                true if (told.iter()).any(|told| matches!(told, Heard::Closed(_))) => {
                    panic!("the app closed the editor with more to say of it")
                }
                true => self.editor_wire.receive(&frame, &mut heard),
                false => self.wire.receive(&frame, &mut told),
            }
            .unwrap_or_else(|error| panic!("{error}"));
        }
        for heard in heard {
            self.heard(heard);
        }
        for told in told {
            // The app's session runs in process (`HeadlessApp`), which takes its hello, frames
            // and the rest without the wire: what else it says there is of its own.
            match told {
                Heard::Told(_, messages) => self.told_host(messages),
                Heard::Closed(_) => self.closed = true,
                _ => {}
            }
        }
        self.answer_wire();
        let mut frames = self.outbound();
        frames.extend(self.serving.take_answers(!frames.is_empty()));
        if !frames.is_empty() {
            self.inbox.push(Inbound::Frames(frames));
        }
    }

    /// Whether `frame` holds the editor's grant or is of a call under it, which goes to the block
    /// stack rather than the root.
    fn is_of_editor(&self, frame: &[u8]) -> bool {
        let of = match FrameHead::of(frame).expect("the app's frame has a head") {
            FrameHead::Start { parent, .. } => parent,
            FrameHead::Cancel { op } | FrameHead::Credit { op, .. } => Some(op),
            FrameHead::Yield { .. } | FrameHead::Complete { .. } => None,
        };
        of.is_some_and(|op| self.editor_wire.serves(op)) || holds(frame)
    }

    /// What both wires hold for the app.
    fn outbound(&mut self) -> Vec<Vec<u8>> {
        let mut frames = self.wire.take_outbound();
        frames.extend(self.editor_wire.take_outbound());
        frames
    }

    /// The sound output the app plays on: what it played, and how it behaves.
    pub fn sound(&self) -> &crate::Sound {
        &self.sound
    }

    /// Answers what the store and the fetches have for the editor since.
    fn answer_wire(&mut self) {
        self.store.sign_in(self.host.account_id());
        self.link.answer(&self.store, &mut self.editor_wire);
        self.fetches.answer(&mut self.editor_wire);
    }

    /// Sends what the fetches have for the editor.
    fn answer_fetches(&mut self) {
        self.answer_wire();
        self.send();
    }

    fn heard(&mut self, heard: EditorHeard) {
        match heard {
            EditorHeard::Watch(open, watch) => {
                if let Some(value) = self.published.get(&open)
                    && !be_sdk_api::starts_anew(open)
                {
                    self.editor_wire.set_published(watch, value.clone());
                }
            }
            EditorHeard::Published(started) => {
                // Taken whatever it asks: the test hosts no previews or shell, which are all
                // be-host denies a published call to.
                self.editor_wire.answer(started.op, Outcome::returned(&()));
                self.extension_calls.push(started);
            }
            EditorHeard::Ended(op) => {
                self.link.ended(op, &self.store);
                if let Some((_, commit)) = self.revision_previews.remove(&op) {
                    self.closed_previews.push(commit);
                }
                self.preview_asks.retain(|(preview, _)| *preview != op);
                self.fetches.ended(op, &mut self.editor_wire);
            }
            EditorHeard::Withdrawn(op) => {
                self.fetches.withdrawn(op, &mut self.editor_wire);
                self.requests.retain(|(asked, _)| *asked != Some(op));
            }
            EditorHeard::Blocks(call) => {
                let author = self.host.account_id();
                self.link
                    .call(call, &self.store, &mut self.editor_wire, author);
            }
            EditorHeard::Service(call) => {
                match call {
                    HostCall::RevisionPreviewNew {
                        resource,
                        block,
                        commit,
                    } => {
                        self.revision_previews
                            .insert(resource.op(), (block, commit));
                    }
                    HostCall::RevisionPreviewOpened { this, reply } => {
                        self.preview_asks.push((this.op(), reply));
                    }
                    // Answered as be-host does, by the type the test registered.
                    HostCall::FileOfContent {
                        reply,
                        block_type,
                        content,
                        name,
                    } => {
                        let file = self
                            .store
                            .file_of(Uuid::from_bytes(block_type), content, &name);
                        let (op, outcome) = reply.answer(&file);
                        self.editor_wire.answer(op, outcome);
                    }
                    call => {
                        let op = call.op();
                        self.requests.push((Some(op), call));
                    }
                }
            }
            EditorHeard::Network(call) => {
                self.fetches.call(call, &mut self.editor_wire);
            }
            EditorHeard::Debug(call) => {
                // The host keeps no performance report and simulates no access in a test.
                match call {
                    DebugCall::Performance { reply, .. }
                    | DebugCall::SimulateAccess { reply, .. } => {
                        let (op, outcome) = reply.answer(&());
                        self.editor_wire.answer(op, outcome);
                    }
                    call => {
                        let (op, outcome) = call.refuse(OpError::Unsupported);
                        self.editor_wire.answer(op, outcome);
                    }
                }
            }
            EditorHeard::Answer(answer) => self.answers.push(answer),
            EditorHeard::Unwatch(_) => {}
        }
    }

    /// What the editor told its host (`shell.tell`).
    fn told_host(&mut self, messages: Vec<ShellMessage>) {
        for message in messages {
            if message == ShellMessage::LeaveFrame {
                self.exited = true;
            }
            self.calls.push(message);
        }
    }

    /// Takes the shell messages `pick` accepts, in the order the editor told them; the rest wait.
    pub fn take_shell_messages<T>(&mut self, pick: impl Fn(&ShellMessage) -> Option<T>) -> Vec<T> {
        let mut taken = Vec::new();
        self.calls.retain(|call| match pick(call) {
            Some(value) => {
                taken.push(value);
                false
            }
            None => true,
        });
        taken
    }

    pub fn clear_calls(&mut self) {
        self.calls.clear();
        self.extension_calls.clear();
        self.take_keyboard_asks();
    }

    /// The `format` item of each copy that has one.
    pub fn take_copied(&mut self, format: &str) -> Vec<be_sdk_api::ClipItem> {
        self.take_shell_messages(|call| match call {
            ShellMessage::Copy(copied) => copied
                .items
                .iter()
                .find(|item| item.format == format)
                .cloned(),
            _ => None,
        })
    }

    /// The failures the editor reported for the host to show (`EditorHost::report_failure`),
    /// in the order it reported them.
    pub fn take_reported_failures(&mut self) -> Vec<String> {
        self.take_shell_messages(|call| match call {
            ShellMessage::ReportFailure(message) => Some(message.clone()),
            _ => None,
        })
    }

    /// How often the editor had the host try again what it could not list
    /// (`EditorHost::try_again`).
    pub fn take_tries_again(&mut self) -> usize {
        self.take_shell_messages(|call| matches!(call, ShellMessage::TryAgain).then_some(()))
            .len()
    }

    /// The plain text of each copy that offered it.
    pub fn take_copied_text(&mut self) -> Vec<String> {
        self.take_copied(be_sdk_api::clipboard::formats::TEXT)
            .into_iter()
            .map(|text| String::from_utf8_lossy(&text.data).into_owned())
            .collect()
    }

    pub fn placed_picker(&self) -> Option<ChildPlacement> {
        self.placed(|content| matches!(content, be_sdk_api::ChildContent::Picker { .. }))
    }

    pub fn placed(
        &self,
        which: impl Fn(&be_sdk_api::ChildContent) -> bool,
    ) -> Option<ChildPlacement> {
        self.children
            .iter()
            .find(|placement| which(&placement.content))
            .cloned()
    }

    pub fn answer_picker(&mut self, pick: be_sdk_beui::BlockPick) {
        self.report_picker(|status| status.picked = Some(pick.clone()));
    }

    pub fn show_picker(&mut self, intrinsic: Vec2, card: bool) {
        self.report_picker(|status| {
            status.state.intrinsic = Some(intrinsic);
            status.card = card;
        });
    }

    fn report_picker(&mut self, report: impl Fn(&mut ChildStatus)) {
        let picker = self
            .placed_picker()
            .expect("the editor placed a picker to report on")
            .child;
        self.report_children(|placement, status| {
            status.interaction = be_sdk_beui::InteractionMode::Live;
            if placement.child == picker {
                report(status);
            }
        });
        self.run();
    }

    /// The actions the editor's view offers (`view-state.actions`), which be-host's palette
    /// lists the live ones of.
    pub fn described_actions(&self) -> &[be_sdk_api::Action] {
        self.view_states
            .get(&self.view().id)
            .map_or(&[], |state| &state.actions)
    }

    pub fn described_action(&self, id: &str) -> be_sdk_api::Action {
        action_of(&self.view_states[&self.view().id], id)
    }

    /// Runs an action of the editor's view by id, as the host's palette and its menus do
    /// (`app.run-action`).
    pub fn run_action(&mut self, id: &str) {
        self.wire.send([AppCall::RunAction {
            view: be_sdk_api::ViewRef {
                instance: self.instance,
                view: self.view().id,
            },
            id: id.to_owned(),
            anchor: None,
        }]);
        self.send();
        self.run();
    }

    /// The palettes the editor asked the host to open (`shell-message.open-palette`).
    pub fn take_palette_opens(&mut self) -> Vec<be_sdk_api::PaletteMode> {
        self.take_shell_messages(|call| match call {
            ShellMessage::OpenPalette(mode) => Some(*mode),
            _ => None,
        })
    }

    pub fn take_picked(&mut self) -> Vec<be_sdk_beui::BlockPick> {
        self.take_shell_messages(|call| match call {
            ShellMessage::Picked(pick) => Some(pick.clone()),
            _ => None,
        })
    }

    pub fn show_dialog(&mut self, block: Uuid, dialog: be_sdk_api::ShellDialog) {
        self.tell(vec![EditorEvent::ShowDialog(DialogRequest {
            block: block.into_bytes(),
            dialog,
        })]);
    }

    /// The host tells the editor it was opened at `at` in its block (`editor-event.reveal`).
    pub fn open_at(&mut self, at: be_sdk_api::SearchLocation) {
        self.tell(vec![EditorEvent::Reveal(at)]);
    }

    pub fn take_renames(&mut self) -> Vec<(Uuid, Option<String>)> {
        self.take_sent_calls(|sent| match sent {
            Sent::Define(block, key, value) if *key == be_sdk_beui::be_block_content::NAME.id => {
                Some((
                    *block,
                    value.as_ref().and_then(|value| {
                        be_sdk_beui::be_block_content::metadata::decode_value(value)
                    }),
                ))
            }
            _ => None,
        })
    }

    pub fn take_definitions(&mut self, key: Uuid) -> Vec<(Uuid, Option<Vec<u8>>)> {
        self.take_sent_calls(|sent| match sent {
            Sent::Define(block, defined, value) if *defined == key => Some((*block, value.clone())),
            _ => None,
        })
    }

    /// Each Export dialog the editor asked the host for (`EditorHost::export_block_with`): its
    /// block and what it runs.
    pub fn take_export_requests(&mut self) -> Vec<(Uuid, be_sdk_api::ExportRequest)> {
        self.take_sent_calls(|sent| match sent {
            Sent::Command(block, be_sdk_api::BlockCommand::Export(request)) => {
                Some((*block, request.clone()))
            }
            _ => None,
        })
    }

    fn take_sent_calls<T>(&mut self, pick: impl Fn(&Sent) -> Option<T>) -> Vec<T> {
        let mut taken = Vec::new();
        self.link.sent.retain(|sent| match pick(sent) {
            Some(value) => {
                taken.push(value);
                false
            }
            None => true,
        });
        taken
    }

    pub fn take_access_changes(&mut self) -> Vec<(Uuid, Uuid, be_sdk_api::AccessLevel)> {
        self.take_requests_where(|call| match call {
            Call::SetAccess {
                block,
                account,
                access,
                ..
            } => Ok((Uuid::from_bytes(block), Uuid::from_bytes(account), access)),
            call => Err(call),
        })
    }

    /// The ownership the editor offered (`host-services.transfer-ownership`): each block and
    /// the account offered it, in order.
    pub fn take_ownership_transfers(&mut self) -> Vec<(Uuid, Uuid)> {
        self.take_requests_where(|call| match call {
            Call::TransferOwnership { block, account, .. } => {
                Ok((Uuid::from_bytes(block), Uuid::from_bytes(account)))
            }
            call => Err(call),
        })
    }

    /// The blocks whose ownership the editor accepted (`host-services.accept-ownership`), in
    /// order.
    pub fn take_ownership_acceptances(&mut self) -> Vec<Uuid> {
        self.take_requests_where(|call| match call {
            Call::AcceptOwnership { block, .. } => Ok(Uuid::from_bytes(block)),
            call => Err(call),
        })
    }

    /// What the editor's log entries announced to the block's other members once the server took
    /// them (`Along::announcement`): the block, the text and the accounts it mentions.
    pub fn take_announced(&mut self) -> Vec<(Uuid, String, Vec<Uuid>)> {
        self.store.take_notified()
    }

    /// What the editor asked of pushes to this device (`host-services.set-push-device`): true
    /// for on.
    pub fn take_push_device_requests(&mut self) -> Vec<bool> {
        self.take_requests_where(|call| match call {
            Call::SetPushDevice { on, .. } => Ok(on),
            call => Err(call),
        })
    }

    /// What the editor said of its phone layout (`host-services.set-phone-layout`), in order.
    pub fn take_phone_layout_requests(&mut self) -> Vec<bool> {
        self.take_requests_where(|call| match call {
            Call::SetPhoneLayout { on, .. } => Ok(on),
            call => Err(call),
        })
    }

    pub fn take_child_commits(
        &mut self,
    ) -> Vec<(ChildId, be_sdk_api::BlockLocation, Option<String>)> {
        self.take_shell_messages(|call| match call {
            ShellMessage::CommitChild(ChildCreation {
                child,
                parent,
                name,
            }) => Some((*child, *parent, name.clone())),
            _ => None,
        })
    }

    pub fn take_view_changes(&mut self) -> Vec<ViewChange> {
        self.take_shell_messages(|call| match call {
            ShellMessage::ChangeView(change) => Some(*change),
            _ => None,
        })
    }

    /// The commands the editor ran of what it placed.
    pub fn take_child_runs(&mut self) -> Vec<ActionRun> {
        self.take_shell_messages(|call| match call {
            ShellMessage::RunAction(run) => Some(run.clone()),
            _ => None,
        })
    }

    /// How many times the editor asked to show its details.
    pub fn take_details(&mut self) -> usize {
        self.take_shell_messages(|call| match call {
            ShellMessage::Details => Some(()),
            _ => None,
        })
        .len()
    }

    pub fn has_requests(&self) -> bool {
        !self.requests.is_empty()
    }

    /// Has the editor's calls of `worker` (be_sdk::worker::Worker::call) answered by `run`, in the
    /// test's own instance as each is made, rather than by an instance of the worker's module:
    /// `Ok` with what the worker answers, or `Err` with why it stopped. A worker the test does not
    /// serve fails every call.
    pub fn serve_worker<Job, Answer>(
        &mut self,
        worker: be_sdk_beui::worker::Worker<Job, Answer>,
        run: impl FnMut(Job) -> Result<Answer, String> + 'static,
    ) where
        Job: for<'any> be_wasm_schema::Decode<'any> + 'static,
        Answer: be_wasm_schema::Encode + 'static,
    {
        worker.serve_for_testing(run);
    }

    /// Whether the editor sent a fetch `take_fetches` has not taken yet.
    pub fn has_fetches(&self) -> bool {
        self.fetches.has_sent()
    }

    /// The requests the editor sent with `EditorHost::fetch` since the last call, each
    /// whole as it asked; answer each with `respond` or `fail_fetch`.
    pub fn take_fetches(&mut self) -> Vec<crate::Fetch> {
        self.fetches.take_sent()
    }

    /// Answers `fetch` with `head`, then its body in `chunks`, each sent once the editor has
    /// credit for it, as a host streams a body that arrives in pieces.
    pub fn respond(
        &mut self,
        fetch: &crate::Fetch,
        head: be_sdk_api::network::ResponseHead,
        chunks: impl IntoIterator<Item = Vec<u8>>,
    ) {
        self.fetches.respond(fetch, head, chunks);
        self.answer_fetches();
    }

    /// Answers `fetch` with `failure`: no response came, or the body ends with it.
    pub fn fail_fetch(&mut self, fetch: &crate::Fetch, failure: be_sdk_beui::Failure) {
        self.fetches.fail(fetch, failure);
        self.answer_fetches();
    }

    /// The links the editor opened with `EditorHost::open_url` since the last call.
    pub fn take_opened_urls(&mut self) -> Vec<String> {
        std::mem::take(&mut self.fetches.opened)
    }

    pub fn take_requests(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.requests)
            .into_iter()
            .map(|(_, call)| call)
            .collect()
    }

    /// Each revision preview the editor waits to see opened since the last call: its block, its
    /// commit, and the reply that opens it (`answer` it with the preview's block id).
    pub fn take_revision_previews(&mut self) -> Vec<AskedPreview> {
        let previews = &self.revision_previews;
        std::mem::take(&mut self.preview_asks)
            .into_iter()
            .filter_map(|(preview, reply)| {
                let (block, commit) = *previews.get(&preview)?;
                Some(AskedPreview {
                    block,
                    commit,
                    reply,
                })
            })
            .collect()
    }

    /// The commits of the revision previews the editor dropped since the last call.
    pub fn take_closed_previews(&mut self) -> Vec<[u8; 32]> {
        std::mem::take(&mut self.closed_previews)
    }

    pub fn take_requests_where<T>(&mut self, pick: impl Fn(Call) -> Result<T, Call>) -> Vec<T> {
        let mut picked = Vec::new();
        for (op, call) in std::mem::take(&mut self.requests) {
            match pick(call) {
                Ok(value) => picked.push(value),
                Err(call) => self.requests.push((op, call)),
            }
        }
        picked
    }

    pub fn take_opens(&mut self) -> Vec<be_sdk_beui::OpenRequest> {
        self.take_sent_calls(|sent| match sent {
            Sent::Open(open) => Some(be_sdk_beui::OpenRequest {
                block_id: Uuid::from_bytes(open.block_id),
                block_type: Uuid::from_bytes(open.block_type),
                via: open.via.map(Uuid::from_bytes),
                editor: open.editor.map(Uuid::from_bytes),
                at: open.at.clone(),
                keyboard: open.keyboard,
            }),
            _ => None,
        })
    }

    pub fn take_block_commands(&mut self) -> Vec<(Uuid, be_sdk_beui::BlockCommand)> {
        self.take_sent_calls(|sent| match sent {
            Sent::Command(block, command) => Some((*block, command.clone())),
            _ => None,
        })
    }

    pub fn take_host_calls<C>(
        &mut self,
        accept: impl Fn(&be_sdk_api::ops::Started) -> Option<C>,
    ) -> Vec<C> {
        let mut taken = Vec::new();
        self.extension_calls.retain(|called| match accept(called) {
            Some(call) => {
                taken.push(call);
                false
            }
            None => true,
        });
        taken
    }

    fn take_frames<T>(&mut self, pick: impl Fn(Uuid, FromEditor) -> Option<T>) -> Vec<T> {
        self.take_sent_calls(|sent| match sent {
            Sent::Frame(block, frame) => pick(*block, frame.clone()),
            _ => None,
        })
    }

    pub fn take_shown_presence(&mut self) -> Vec<ShownPresence> {
        self.take_frames(|block, frame| match frame {
            FromEditor::ShowPresence { kind, value } => Some(ShownPresence {
                block: Some(block),
                kind,
                value,
            }),
            _ => None,
        })
    }

    pub fn take_sent_to_peers<M: be_sdk_beui::be_block_content::presence::ChannelKind>(
        &mut self,
    ) -> Vec<(Option<u64>, M)> {
        self.take_frames(|_, frame| match frame {
            FromEditor::SendToPeers {
                to,
                channel,
                payload,
            } if channel == M::ID => M::decoded(&payload).map(|message| (to, message)),
            _ => None,
        })
    }

    pub fn pointer_locked(&self) -> bool {
        self.window.pointer_locked
    }

    pub fn intrinsic_size(&self) -> Option<Vec2> {
        self.said.intrinsic
    }

    fn view(&self) -> View {
        match self.kind {
            Kind::Preview(_) => View::PREVIEW,
            Kind::Artifact | Kind::Settings => View::ARTIFACT_SETTINGS,
            Kind::Frame(_)
            | Kind::Creation
            | Kind::Picker
            | Kind::Rename(..)
            | Kind::Export
            | Kind::Join(_)
            | Kind::Host(_) => View::MAIN,
        }
    }

    /// Paints `frames` before returning, as a gesture does, or keeps them for the frame
    /// `in_one_frame` paints.
    fn perform(&mut self, frames: Frames) {
        self.frames.extend(frames);
        if !self.one_frame {
            self.run();
        }
    }

    /// Paints everything `input` gives with `pen`, `eraser`, `predict`, `hold_modifiers` and
    /// the host's keys in one frame, as a device that coalesces its samples delivers them. The
    /// other gestures paint their own frames, so they are not given inside it.
    pub fn in_one_frame(&mut self, input: impl FnOnce(&mut Self)) {
        assert!(!self.one_frame, "in_one_frame does not nest");
        self.one_frame = true;
        input(self);
        self.one_frame = false;
        let events: Vec<Input> = std::mem::take(&mut self.frames)
            .into_iter()
            .flatten()
            .collect();
        self.perform(vec![events]);
    }

    pub fn handles_back(&self) -> bool {
        self.window.handles_back
    }

    pub fn wants_keyboard(&self) -> bool {
        self.window.wants_keyboard
    }

    pub fn window(&self) -> &be_sdk_api::WindowRequests {
        &self.window
    }

    pub fn intercepted_keys(&self) -> Vec<KeyChord> {
        self.window.intercepted_keys.clone()
    }

    pub fn host_key(&mut self, modifiers: Modifiers, key: Key) -> bool {
        self.hold_host_key(modifiers, key, 0)
    }

    pub fn hold_host_key(&mut self, modifiers: Modifiers, key: Key, repeats: usize) -> bool {
        if !self
            .intercepted_keys()
            .contains(&KeyChord::new(key, modifiers))
        {
            return false;
        }
        let mut frames = self.gestures.hold(modifiers);
        let presses = std::iter::once((true, false))
            .chain(std::iter::repeat_n((true, true), repeats))
            .chain(std::iter::once((false, false)))
            .map(|(pressed, repeat)| Input::InterceptedKey {
                key,
                pressed,
                repeat,
            });
        match frames.last_mut() {
            Some(last) => last.extend(presses),
            None => frames.push(presses.collect()),
        }
        self.perform(frames);
        true
    }

    pub fn host_tap(&mut self, key: Key) -> bool {
        if self.desk_tap(key) {
            self.perform(Vec::new());
            return true;
        }
        if !self.intercepted_keys().contains(&KeyChord::tap(key)) {
            return false;
        }
        self.perform(vec![vec![Input::InterceptedTap(key)]]);
        true
    }

    pub fn hold_modifiers(&mut self, modifiers: Modifiers) {
        let frames = self.gestures.hold(modifiers);
        self.perform(frames);
    }

    pub fn secondary_drag(&mut self, from: Pos2, to: Pos2) {
        self.down(from, PointerButton::Secondary);
        self.up(to, PointerButton::Secondary);
    }

    pub fn pen(&mut self, phase: PenPhase, pos: Pos2, pressure: f32) {
        let frames = self.gestures.pen_sample(
            phase,
            pos,
            Pen {
                pressure,
                ..Pen::default()
            },
        );
        self.perform(frames);
    }

    pub fn eraser(&mut self, phase: PenPhase, pos: Pos2) {
        let eraser = Pen {
            pressure: 1.0,
            tilt: Vec2::ZERO,
            eraser: true,
        };
        let frames = self.gestures.pen_sample(phase, pos, eraser);
        self.perform(frames);
    }

    /// Zooms the editor's view as the host does for a pinch on it, without the pinch
    /// reaching the editor (a `pinch` gesture is the pinch itself).
    pub fn zoom_view(&mut self, pos: Pos2, factor: f32) {
        self.steps.push(format!(
            "drive pinch {} {factor}",
            Target::point(pos).word(1.0)
        ));
        self.pinch_view_at(factor, pos);
        self.run();
    }

    /// Gives where the device predicts the pointer goes next, painting the frame that takes
    /// it; `in_one_frame` gives it with the samples it follows.
    pub fn predict(&mut self, pos: Pos2) {
        self.perform(vec![vec![Input::Predicted(pos)]]);
    }

    /// Spends a frame on each point and releases in a frame of its own, for a gesture whose
    /// path matters (a lasso) or that should come to rest where it ends.
    pub fn drag_along(&mut self, points: &[Pos2]) {
        let (Some(&from), Some(&to)) = (points.first(), points.last()) else {
            return;
        };
        self.down(from, PointerButton::Primary);
        for &at in &points[1..] {
            self.hover(at);
        }
        self.up(to, PointerButton::Primary);
    }

    /// Takes the keyboard from the editor's view, as when its window loses the focus (`drive
    /// blur`); `focus` gives it back.
    pub fn blur(&mut self) {
        self.gesture("blur", &[], &[]);
    }

    pub fn focus(&mut self) {
        self.gesture("focus", &[], &[]);
    }

    fn painted(&self) -> Snapshot {
        let behind =
            beui::styled::Theme::of(self.document().preferences().current().theme).background;
        let shown = self
            .shown_output()
            .expect("the editor has not drawn its window yet");
        let painting = beui::native::painting::painting(
            shown,
            self.size,
            shown.pixels_per_point,
            behind,
            beui::native::painting::Punches::Shown,
        )
        .and_then(Snapshot::of_painting);
        painting.expect("the painting could not be rendered")
    }
}

impl<A: BeuiRoot + AppEditor> Gui for BeuiTest<A> {
    type DocumentRef<'a> = std::cell::Ref<'a, Document>;
    type DocumentMut<'a> = std::cell::RefMut<'a, Document>;

    fn document(&self) -> std::cell::Ref<'_, Document> {
        self.app
            .document()
            .expect("the editor has not built its view yet")
    }

    fn document_mut(&mut self) -> std::cell::RefMut<'_, Document> {
        self.app
            .document_mut()
            .expect("the editor has not built its view yet")
    }

    fn tree(&self) -> std::rc::Rc<beui::native::accessibility_dump::Rendered> {
        self.tree.rendered()
    }

    fn size(&self) -> Vec2 {
        self.size
    }

    fn pixels_per_point(&self) -> f32 {
        1.0
    }

    /// Plans the gesture's frames as drive does, queues them (on the desk, through its
    /// windows) and paints them with `run`.
    fn gesture(&mut self, command: &str, arguments: &[String], targets: &[Target]) {
        assert!(
            !self.one_frame,
            "{command} paints its own frames, so in_one_frame does not take it"
        );
        let mut step = format!("drive {command}");
        for word in arguments {
            let plain = !word.is_empty()
                && word
                    .chars()
                    .all(|character| character.is_ascii_graphic() && !"\"'\\".contains(character));
            match plain {
                true => step.push_str(&format!(" {word}")),
                false => step.push_str(&format!(" {word:?}")),
            }
        }
        self.steps.push(step);
        let points: Vec<(String, Pos2)> = targets
            .iter()
            .map(|target| (target.word(1.0), self.point(target.clone())))
            .collect();
        let at = |word: &str| {
            points
                .iter()
                .find(|(named, _)| named == word)
                .map(|(_, at)| *at)
                .ok_or_else(|| format!("{word} is not one of the targets"))
        };
        let frames = drive::plan(&mut self.gestures, command, arguments, 1.0, &at)
            .and_then(|frames| frames.ok_or_else(|| format!("{command} gives no input")))
            .unwrap_or_else(|error| panic!("{error}\n{}", self.replay()));
        match self.desk.is_some() && matches!(command, "click" | "move" | "down" | "up" | "drag") {
            true => self.desk_perform(frames),
            false => self.frames.extend(frames),
        }
        self.run();
    }

    /// Paints the queued frames, then applies the editor's operations to what the host holds
    /// and sends them back marked as its own, painting again until nothing changes.
    fn run(&mut self) {
        let frames = std::mem::take(&mut self.frames);
        if frames.is_empty() {
            self.step(Vec::new());
        }
        for events in frames {
            self.step(events);
        }
        for _ in 0..HOST_ROUNDS {
            self.store.sign_in(self.host.account_id());
            if self.inbox.is_empty() && !self.store.pending(self.instance) {
                break;
            }
            self.step(Vec::new());
        }
    }

    fn settled(&self) -> bool {
        self.output.as_ref().is_none_or(|output| {
            !self.shown_changed() && output.repaint_after > std::time::Duration::ZERO
        })
    }

    fn last_frame(&self) -> (bool, std::time::Duration) {
        self.output
            .as_ref()
            .map_or((false, std::time::Duration::MAX), |output| {
                (self.shown_changed(), output.repaint_after)
            })
    }

    /// Moves the test's clock on without painting and hands the app what the host queued, as
    /// a call reaches an idle editor between frames. The editor's frame clock is this clock,
    /// one frame interval per painted frame, so timers cost no real time and land on the same
    /// frame on every machine.
    fn advance(&mut self, by: std::time::Duration) {
        self.clock += by;
        for message in std::mem::take(&mut self.inbox) {
            self.deliver(message);
        }
        self.hear();
    }

    fn wakes(&self) -> &Wakes {
        &self.wakes
    }

    fn steps(&self) -> &[String] {
        &self.steps
    }

    fn shows_whole(&self, rect: Rect) -> bool {
        self.desk.is_some() || self.rect().contains_rect(rect)
    }

    fn point(&mut self, target: Target) -> Pos2 {
        match target {
            Target::Id(id, offset) if self.desk.is_some() => {
                self.reveal(&id);
                self.desk_point(&id, offset).unwrap_or_else(|| {
                    panic!(
                        "no element with test id {id:?} on the desk\n{}",
                        self.replay()
                    )
                })
            }
            Target::Id(id, offset) => {
                self.reveal(&id);
                match offset {
                    Some(offset) => self.rect_of(&id).min + offset,
                    None => self.point_of(&id),
                }
            }
            Target::Point(at) => at,
            Target::Text(text) => panic!(
                "an app test finds a target by its test id or a point, not by text: {text:?}\n{}",
                self.replay()
            ),
        }
    }
}

impl<A: BeuiRoot + AppEditor> Snapshots for BeuiTest<A> {
    fn capture(&mut self) -> Snapshot {
        self.painted()
    }

    fn out_of_bounds(&self) -> Vec<String> {
        self.document()
            .overflows()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn recording(&mut self) -> &mut Recording {
        &mut self.recording
    }
}

/// `value` as the app reads it from its bytes in the protocol's format (be-wasm-schema).
fn roundtrip<T: be_wasm_schema::Encode + for<'any> be_wasm_schema::Decode<'any>>(
    value: T,
    what: &str,
) -> T {
    be_wasm_schema::encode(&value)
        .ok()
        .and_then(|bytes| be_wasm_schema::decode(&bytes).ok())
        .unwrap_or_else(|| panic!("{what} could not be read back"))
}

/// What `A`'s manifest says its editor can do, as be-sdk hands it the editor it opens
/// (`EditorHost::capabilities`): its first editor's, which a root several editors share is given
/// alike.
fn capabilities<A: AppEditor>() -> be_sdk_descriptors::EditorCapabilities {
    let manifest =
        be_sdk_manifest::ManifestDocument::parse(A::MANIFEST).expect("the app's manifest parses");
    let editor = A::EDITORS[0];
    match manifest.editors.0.iter().find(|(name, _)| *name == editor) {
        Some((_, document)) => document.capabilities,
        // A host component is no editor: it has no frame to be capable of anything in.
        None if is_host(&manifest, editor) => be_sdk_descriptors::EditorCapabilities::default(),
        None => panic!("the app's manifest names no editor {editor:?}"),
    }
}

/// Whether `manifest` names `name` among its host components.
fn is_host(manifest: &be_sdk_manifest::ManifestDocument, name: &str) -> bool {
    manifest.hosts.0.iter().any(|(host, _)| host == name)
}

/// The deepest the host zooms the editor `A`: its manifest's `max_zoom`, or be-host's default.
/// A root several editors share must be given the same by each.
fn max_zoom<A: AppEditor>() -> f32 {
    let manifest =
        be_sdk_manifest::ManifestDocument::parse(A::MANIFEST).expect("the app's manifest parses");
    let zooms: Vec<f32> = A::EDITORS
        .iter()
        .filter(|editor| !is_host(&manifest, editor))
        .map(|editor| {
            let (_, document) = manifest
                .editors
                .0
                .iter()
                .find(|(name, _)| name == editor)
                .unwrap_or_else(|| panic!("the app's manifest names no editor {editor:?}"));
            document
                .capabilities
                .max_zoom
                .map_or(MAXIMUM_ZOOM, |zoom| zoom as f32)
        })
        .collect();
    let Some(&first) = zooms.first() else {
        // A host component's root, which is never zoomed.
        return MAXIMUM_ZOOM;
    };
    assert!(
        zooms.iter().all(|zoom| *zoom == first),
        "the editors {:?} share a root but not a max_zoom",
        A::EDITORS
    );
    first
}

struct Viewport {
    zoom: f32,
    max_zoom: f32,
    pan: Vec2,
    moved: bool,
    /// The pinches read since it last settled, each by how much and about where.
    pinches: Vec<(f32, Pos2)>,
    world: Option<Vec2>,
    fitted: Option<FitArea>,
    sent: Option<(Rect, f32)>,
    pan_drags: usize,
}

impl Viewport {
    fn new(max_zoom: f32) -> Self {
        Self {
            zoom: 1.0,
            max_zoom,
            pan: Vec2::ZERO,
            moved: false,
            pinches: Vec::new(),
            world: None,
            fitted: None,
            sent: None,
            pan_drags: 0,
        }
    }

    fn show(&mut self, view: Rect, scale: f32, region: Rect, origin: Pos2) {
        let scale = scale.max(f32::EPSILON);
        self.zoom = scale;
        self.pan = view.center() + origin.to_vec2() - region.center();
        self.world = Some(view.size() / scale);
        self.moved = true;
        self.sent = Some((view, scale));
    }

    fn content(&self, region: Rect, intrinsic: Option<Vec2>) -> Vec2 {
        self.world.unwrap_or_else(|| {
            intrinsic
                .unwrap_or(Vec2::ZERO)
                .max(region.size())
                .max(Vec2::new(1.0, 1.0))
        })
    }

    fn place(
        &mut self,
        region: Rect,
        origin: Pos2,
        intrinsic: Option<Vec2>,
    ) -> Option<(Rect, f32)> {
        let size = self.content(region, intrinsic) * self.zoom;
        let center = region.center() + self.pan;
        let view = Rect::from_min_size(center - size * 0.5, size).translate(-origin.to_vec2());
        let sent = (view, self.zoom);
        if self.sent == Some(sent) {
            return None;
        }
        self.sent = Some(sent);
        Some(sent)
    }

    fn settle(
        &mut self,
        sent: &mut Vec<ShellMessage>,
        region: Rect,
        origin: Pos2,
        intrinsic: Option<Vec2>,
        drawn: bool,
    ) {
        let mut changes = Vec::new();
        sent.retain(|call| match call {
            ShellMessage::ChangeView(change) => {
                changes.push(*change);
                false
            }
            _ => true,
        });
        for (factor, at) in std::mem::take(&mut self.pinches) {
            self.zoom_at(factor, at + origin.to_vec2(), region);
        }
        for change in changes {
            match change {
                ViewChange::KeepFitted(area) => self.fitted = area,
                ViewChange::Fit => self.moved = false,
                ViewChange::Pan(by) => {
                    self.pan += by;
                    self.moved = true;
                }
                ViewChange::Zoom(factor) => self.zoom_at(factor, region.center(), region),
                ViewChange::Show(ViewTarget { world, at, scale }) => {
                    let scale = scale.unwrap_or(self.zoom);
                    self.zoom = scale.clamp(MINIMUM_ZOOM, self.max_zoom);
                    self.pan = at - world.to_vec2() * self.zoom
                        + origin.to_vec2()
                        + self.content(region, intrinsic) * (self.zoom * 0.5)
                        - region.center();
                    self.moved = true;
                }
                ViewChange::PanDrag => self.pan_drags += 1,
            }
        }
        if let Some(area) = self.fitted.filter(|_| drawn && !self.moved) {
            let content = self.content(region, intrinsic);
            let (scale, centre) = area.fit(content, region.size());
            self.zoom = scale.clamp(MINIMUM_ZOOM, self.max_zoom);
            self.pan = (content * 0.5 - centre.to_vec2()) * self.zoom;
        }
    }

    fn zoom_at(&mut self, factor: f32, anchor: Pos2, region: Rect) {
        let zoom = (self.zoom * factor).clamp(MINIMUM_ZOOM, self.max_zoom);
        let anchor = anchor - region.center();
        self.pan = anchor - (anchor - self.pan) * (zoom / self.zoom);
        self.zoom = zoom;
        self.moved = true;
    }
}

fn action_of(view: &be_sdk_api::ViewState, id: &str) -> be_sdk_api::Action {
    let action = view.actions.iter().find(|action| action.id == id);
    action
        .cloned()
        .unwrap_or_else(|| panic!("the view offers no action {id:?}"))
}

fn available_status(
    instance: EditorInstanceId,
    view: ViewId,
    placement: &ChildPlacement,
) -> ChildStatus {
    ChildStatus {
        instance,
        view,
        child: placement.child,
        state: EditorState::default(),
        card: false,
        frame: Default::default(),
        answer: None,
        available: true,
        active: false,
        interaction: be_sdk_beui::InteractionMode::Preview,
        capabilities: be_sdk_beui::EditorCapabilities::default(),
        resize: be_sdk_beui::ResizeMode::None,
        error: None,
        reopens: false,
        creation: None,
        preview: Default::default(),
        picked: None,
        title: None,
        icon: None,
        group: None,
        raised: 0,
        rung: 0,
        unresponsive: false,
        notice: None,
    }
}
