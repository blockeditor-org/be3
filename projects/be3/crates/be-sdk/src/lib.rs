pub use be_block;
pub use be_block_content;
pub use be_lib_geometry as geometry;
/// Workers: work off the app's thread, in a module of its own (projects/be3/guides/adding_an_app.md, Workers).
pub use be_sdk_worker as worker;

pub mod account;
pub mod agents;
mod app;
mod asked;
mod clock;
pub mod command;
mod content;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod cooldown;
pub mod desktop;
mod docks;
pub mod driver;
mod editor;
pub mod editor_session;
mod events;
pub mod fonts;
mod graph;
pub mod headless;
mod host;
mod layered_settings;
mod link;
mod live;
mod module;
pub mod network;
#[cfg(target_arch = "wasm32")]
mod panes;
pub mod placer;
#[cfg(target_arch = "wasm32")]
mod previews;
pub use be_block::root_settings;
#[cfg(target_arch = "wasm32")]
mod runtime;
mod screens;
pub mod session;
pub mod shell;
mod staged_files;
mod state;
mod surroundings;
pub mod testing;
pub mod toolkit;
#[cfg(target_arch = "wasm32")]
mod wasm;
mod wire;

pub use app::{Anchored, App, Frame, Opening, ShownView, ViewHandler, fitted_pixels};
#[cfg(target_arch = "wasm32")]
pub use app::{PaintTarget, SurfaceGpu, surface_gpu};
pub use asked::{Asked, Task};
pub use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
pub use be_sdk_api::accesskit;
pub use be_sdk_api::blocks::{
    BlockHistory, ChannelEvent, HistoryRequest, HostingHere, JoinedMember, Lifted, MemberEvent,
    MemberSaid, OpenRequest, PagePlace, ShowRequest,
};
/// The clipboard's formats and items, which a view names the formats it takes a paste in with
/// (`WindowRequests::pastes`).
pub use be_sdk_api::clipboard;
pub use be_sdk_api::shell_types::{ActionOf, DockedTab};
pub use be_sdk_api::{
    AccessGrant, AccessLevel, AccessListing, AccountRole, AccountStorage, Action, ArtifactAction,
    ArtifactState, AudioOutput, BlockAgent, BlockCommand, BlockFilter, BlockMember, BlockMute,
    BlockParent, BlockPick, BlockQuery, BlockSize, BlockTypeDescriptor, CapturedChord,
    CapturedTrigger, Catalog, ChildContent, ChildId, ChildLayer, ChildMode, ChildOperations,
    ChildPlacement, ChildPreview, ChildStatus, ConflictSide, CreationProgress, CursorIcon,
    Description, DialogAnswer, DialogFrame, DisplayMode, DragEnd, DropAction, EditorDescriptor,
    EditorInstanceId, EditorState, Edits, EndingAnswer, ExportRequest, ExporterDescriptor, Failure,
    FileSave, Focus, FrameSpec, HostContact, HostDisplay, HostImage, HostNotificationAction,
    HostPanel, HostProgram, HostTrayItem, HostWindow, HostWindowId, ImeArea, ImportedBlock,
    IncomingNotification, Input, InputCapture, InputReach, Key, KeyChord, KeyboardLayout,
    KeyboardLayouts, LinkAdmits, MediaLevel, MediaLevels, MediaRequest, MenuAction, MenuEntry,
    MenuPin, MenuSubmenu, Modifiers, MovedBlock, NotificationCloseReason, NotificationInbox,
    NotificationReport, NotificationRequest, NotificationSignal, NotificationUrgency, NotifyMode,
    Occluder, OfferedLevel, OpenArtifact, OpenExport, OpenPicker, OpenProgram, OpenRename,
    PastedBlock, PenPhase, PickPurpose, PickableWindow, PickedBlock, Picture, PlayerCommand,
    PointerButton, PointerDevice, Pointing, PowerAction, PowerAvailability, Press, PressClaim,
    PreviewImage, ProgramAction, ProgramCatalog, RemapState, Revision, RevisionsPage, Rotation,
    ScreenPlacement, ScrollDelta, SecretText, SessionEnd, ShareLink, ShellDialog, Stepped, Stopped,
    StoredHead, SurfaceRect, TemplateCategory, TemplateDescriptor, TerminalHostBe,
    TerminalHostDownload, TerminalHostFile, TerminalHostSource, TimedInput, TopBar, TouchPhase,
    TrayClick, TrayMenuEntry, TrayMenuItem, TrayRequest, TrayStatus, TrayToggle, Unreadable,
    VersionBranch, VersionChange, VersionChangeKind, VersionCommand, VersionCommit,
    VersionOperation, VersionStatus, ViewState, Watched, WheelTurn, WifiLink, WifiNetwork,
    WifiRequest, WifiSecurity, WifiStatus, WindowKind, WindowOrigin, WindowRequests,
};
pub use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, HostTransform, HostView, ParentView, View, ViewAnchor,
    ViewEdge, ViewEffects, ViewId, ViewPlacement, ViewRef,
};
pub use be_sdk_api::{
    EffectSlab, HostDevice, HostEffects, KeptStorage, Motion, PreferenceLayer, Preferences,
    PushDevice, ThemeKind,
};
pub use be_sdk_api::{NamedBlock, Search, SearchHit, SearchLocation, SearchResults};
pub use be_sdk_type_guest::editor::{
    EditorOperation, FromEditor, LackingEdit, PeerMessage, PeerPresence, ToEditor,
};
pub use be_sdk_ui;
pub use clock::{frame_time, instant_at, wall_clock};
pub use content::{ContentGesture, LiveContent, Objects, Projected};
pub use editor::{
    Artifact, ChildState, ChildTarget, Creation, Editor, NewBlock, OwnedEditor, Peer, PlacedChild,
    PointScale, Regenerate, SubregionContent, fit_content, short_id,
};
pub use events::ShellRequest;
pub use graph::{BlockInfo, BlockList};
pub use host::{
    FileFilter, HeadRead, Pasted, PerformanceMeasurementGuard, PerformanceReporter,
    RevisionPreview, SavedFile, StoredFile, Waker,
};
pub use layered_settings::{
    KeptEdit, SettingsAnswer, SettingsChangeLog, SettingsLayers, SettingsTarget, Unwritten,
};
pub use live::Live;
pub use module::Module;
#[cfg(target_arch = "wasm32")]
pub use previews::preview_texture;
pub use staged_files::StagedFiles;
pub use state::Subscription;
pub use surroundings::{host_preferences, host_utc_offset};
#[cfg(target_arch = "wasm32")]
pub use wgpu;

#[doc(hidden)]
pub mod __private {
    #[cfg(target_arch = "wasm32")]
    pub use be_wasm_guest_abi::{Flow, Guest, Waker, guest};

    #[cfg(target_arch = "wasm32")]
    pub use crate::wasm::Editor;

    #[cfg(target_arch = "wasm32")]
    pub struct EditorEntry {
        name: &'static str,
        open: fn(crate::Opening) -> Box<dyn std::any::Any>,
        views: fn(&crate::Module) -> Box<dyn crate::ViewHandler>,
    }

    #[cfg(target_arch = "wasm32")]
    pub fn editor_entry<P: crate::App>(name: &'static str) -> EditorEntry {
        EditorEntry {
            name,
            open: P::open,
            views: P::views,
        }
    }

    /// Starts an app's commands (`commands!`): `open` opens whichever editor it is asked for.
    #[cfg(target_arch = "wasm32")]
    pub fn start_commands(
        name: &str,
        open: fn(crate::Opening) -> Box<dyn std::any::Any>,
        waker: Waker,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Editor, String> {
        let opener = crate::screens::Opener {
            open,
            views: |_| panic!("an app's commands show nothing"),
        };
        let started = crate::wasm::Started {
            openers: vec![(None, opener)],
            id: name.to_owned(),
            name: name.to_owned(),
            version: String::new(),
        };
        Editor::start(started, waker, outbound)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn open_command<F>(
        opening: crate::Opening,
        run: fn(crate::Editor, Vec<String>) -> F,
    ) -> Box<dyn std::any::Any>
    where
        F: Future<Output = Result<(), String>> + 'static,
    {
        crate::command::open(opening, run)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start_wasm(
        manifest: &str,
        entries: Vec<EditorEntry>,
        waker: Waker,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Editor, String> {
        let manifest = parsed(manifest);
        let name = &manifest.identity.name;
        let mut declared: Vec<_> = manifest
            .editors
            .iter()
            .map(|editor| editor.name.as_str())
            .chain(manifest.hosts.iter().map(|host| host.name.as_str()))
            .collect();
        let mut implemented: Vec<_> = entries.iter().map(|entry| entry.name).collect();
        declared.sort_unstable();
        implemented.sort_unstable();
        assert_eq!(
            declared, implemented,
            "{name} must implement exactly the editors and host components its manifest declares"
        );
        let openers = entries
            .into_iter()
            .map(|entry| {
                let id = manifest
                    .editors
                    .iter()
                    .find(|editor| editor.name == entry.name)
                    .map(|editor| editor.id)
                    .or_else(|| {
                        manifest
                            .hosts
                            .iter()
                            .find(|host| host.name == entry.name)
                            .map(|host| host.id)
                    })
                    .expect("every entry names a declared editor or host component");
                let opener = crate::screens::Opener {
                    open: entry.open,
                    views: entry.views,
                };
                (Some(id), opener)
            })
            .collect();
        let identity = manifest.identity;
        let started = crate::wasm::Started {
            openers,
            id: identity.id,
            name: identity.name,
            version: identity.version,
        };
        Editor::start(started, waker, outbound)
    }

    pub fn parsed(manifest: &str) -> be_sdk_manifest::AppManifest {
        be_sdk_manifest::manifest_from_json(manifest)
            .unwrap_or_else(|error| panic!("this app's manifest is invalid: {error}"))
    }
}

#[cfg(target_arch = "wasm32")]
#[macro_export]
macro_rules! platform_entry {
    ($start:expr) => {
        struct AppGuest($crate::__private::Editor);

        impl $crate::__private::Guest for AppGuest {
            fn start(
                waker: $crate::__private::Waker,
                outbound: &mut Vec<Vec<u8>>,
            ) -> Result<Self, String> {
                $start(waker, outbound).map(AppGuest)
            }

            fn step(
                &mut self,
                inbound: Vec<Vec<u8>>,
                outbound: &mut Vec<Vec<u8>>,
            ) -> Result<$crate::__private::Flow, String> {
                self.0.step(inbound, outbound)
            }
        }

        $crate::__private::guest!(AppGuest);
    };
}

#[cfg(not(target_arch = "wasm32"))]
#[macro_export]
macro_rules! platform_entry {
    ($start:expr) => {};
}

/// The entry points of an app's commands, a program of their own
/// (projects/be3/guides/adding_an_app.md, "Commands"): `$run`, an
/// `async fn(Editor, Vec<String>) -> Result<(), String>`, runs on the block the program is opened
/// on, with what was typed after it.
#[macro_export]
macro_rules! commands {
    ($run:expr) => {
        $crate::platform_entry!(|waker, outbound| $crate::__private::start_commands(
            module_path!(),
            |opening| $crate::__private::open_command(opening, $run),
            waker,
            outbound
        ));
    };
}

#[macro_export]
macro_rules! app {
    ($manifest:expr, { $($name:ident => $app:ty),+ $(,)? }) => {
        const APP_MANIFEST: &str = include_str!($manifest);

        $crate::platform_entry!(|waker, outbound| $crate::__private::start_wasm(
            APP_MANIFEST,
            vec![$(
                $crate::__private::editor_entry::<$app>(stringify!($name))
            ),+],
            waker,
            outbound
        ));
    };
}
