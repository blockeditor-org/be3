pub use be_sdk_beui_dock::picture_image;
pub use beui;
pub use beui::{FileFilter, PickedFile};
#[cfg(test)]
extern crate be_sdk_beui_platform as _;
pub use be_sdk;
pub use be_sdk::*;
pub use beui::reactive;

pub mod beui_frame;
mod block_link;
pub mod block_menu;
pub mod block_tree;
mod child;
mod chrome;
mod content;
mod creation_dialog;
mod dialog;
mod docked;
mod drags;
mod early_badge;
mod editor;
mod export;
mod file_chooser;
mod fitting;
pub mod headless;
mod instance;
mod layered_settings;
mod live;
mod loading;
mod module;
mod people;
mod picking;
mod popover;
mod preview;
mod recent;
mod related_content;
mod rotation;
pub mod sections;
pub mod version_control;
mod zoom;

pub use be_sdk_beui_platform_api::utc_offset;
pub use beui_frame::phone_layout;
pub use block_link::{BlockDisplay, BlockLink, block_icon_color, label_glyph, watch_block_label};
pub use child::{ChildBlock, ChildBlockHandle, ChildDockTab, Subregion};
pub use chrome::{NARROW_WIDTH, SIDE_PANEL_WIDTH, narrow_chrome};
pub use content::{ContentProjection, DragHold, Lacking, Payload, keep};
pub use creation_dialog::CreationDialog;
pub use docked::SavedDockLayout;
pub use drags::Arrival;
pub use early_badge::early_badge;
pub use editor::{
    EditorExt, KindsAbove, OrganizationLayers, OwnHistory, SetKind, SettingsExt, ViewStateHandle,
};
pub use export::{ExportSettings, Exporter, ExporterOf, Made};
pub use file_chooser::{ContentFileCreation, ContentFileReplace, FileChooser};
pub use fitting::Fitting;
pub use instance::BeuiApp;
pub use layered_settings::{
    ChangesToast, LayeredSettings, LayeredSettingsRow, SettingHandle, SettingsChanges,
};
pub use live::LiveExt;
pub use loading::{FailedChild, FailedPane, Loaded, LoadingPane, answer, hold_picture_while};
pub use people::{PeopleBar, Person};
pub use picking::PickAnchor;
pub use recent::{Recent, RecentTab, SavedDocument, blocks_there, documents_there};
pub use related_content::RelatedContent;
pub use rotation::RotationPicker;
pub use version_control::{VersionHistory, VersionSteps};
pub use zoom::{ZoomActions, ZoomBar};

/// What an app shows where it was opened as something its root is not.
#[beui::reactive::component]
fn Unoffered(line: &'static str) -> beui::styled::Root {
    beui::reactive::view! {
        <beui::styled::Root>
            <beui::styled::Page>
                <beui::styled::Text>{line}</beui::styled::Text>
            </beui::styled::Page>
        </beui::styled::Root>
    }
}

#[beui::reactive::component]
pub trait BeuiRoot: 'static {
    /// The editor's view. A host component's root (`host`) is never shown, so it keeps this
    /// empty one.
    #[beui::reactive::component]
    fn View(editor: Editor) -> beui::styled::Root {
        let _ = editor;
        beui::reactive::view! {
            <beui::styled::Root>
                <beui::styled::Frame />
            </beui::styled::Root>
        }
    }
    #[beui::reactive::component]
    fn Preview(editor: Editor) -> beui::NodeId {
        let _ = editor;
        beui::reactive::view! {
            <beui::styled::Frame />
        }
    }
    /// What a Join member of the block sees (`be_sdk::Opening::Join`), who has none of its content.
    #[beui::reactive::component]
    fn Join(editor: Editor) -> beui::styled::Root {
        let _ = editor;
        beui::reactive::view! {
            <Unoffered line="This app has nothing to show someone who joins." />
        }
    }
    /// The picker of blocks `open` asks for.
    #[beui::reactive::component]
    fn Picker(editor: Editor, open: OpenPicker) -> beui::styled::Root {
        let _ = (editor, open);
        beui::reactive::view! {
            <Unoffered line="This app has no picker of blocks." />
        }
    }
    /// The dialog that renames the block `open` names.
    #[beui::reactive::component]
    fn Rename(editor: Editor, open: OpenRename) -> beui::NodeId {
        let _ = (editor, open);
        beui::reactive::view! {
            <beui::styled::Page>
                <beui::styled::Text>
                    "This app has no dialog to rename a block in."
                </beui::styled::Text>
            </beui::styled::Page>
        }
    }
    #[beui::reactive::component]
    fn Creation(creation: Creation) -> beui::NodeId {
        let _ = creation;
        beui::reactive::view! {
            <beui::styled::Frame />
        }
    }
    /// Makes the block. A `Creation` that says how itself (`Creation::on_create`) makes it
    /// instead, and this is not called.
    fn create_block(creation: &Creation) -> Result<uuid::Uuid, String> {
        let _ = creation;
        Err("this editor does not create blocks".to_owned())
    }
    /// Runs a host component (the manifest's `hosts`, projects/be3/guides/apps/host_services.md, "Host
    /// components"), once, as it opens on its block, in a scope that lives as long as it does:
    /// it has no view, so what it does it starts here, with effects on the editor's content.
    fn host(editor: Editor) {
        let _ = editor;
    }
    /// What the editor exports its block as, each named as the manifest's `exporters` name
    /// it (projects/be3/guides/apps/editor.md, "Exporting").
    fn exporters() -> Vec<Exporter> {
        Vec::new()
    }
    fn intrinsic_size() -> Option<beui::Vec2> {
        None
    }
}

pub fn context() -> beui::native::Context {
    be_sdk_beui_platform_api::runtime().context()
}

/// A root an app's manifest declares editors of: `beui_app!` implements it for each root it
/// names, so whatever runs the root (be-sdk-test's `BeuiTest`) reads what the manifest says of
/// it, such as the camera limits the host gives it.
pub trait AppEditor {
    /// The app's `manifest.json`.
    const MANIFEST: &'static str;
    /// The keys under the manifest's `editors` this root is the editor of.
    const EDITORS: &'static [&'static str];
}

/// The app's entry point: `name => Root` for each editor of the manifest, or
/// `first | second => Root` for one root several editors share.
#[macro_export]
macro_rules! beui_app {
    ($manifest:expr, { $($($name:ident)|+ => $root:ty),+ $(,)? }) => {
        $crate::__beui_app_entries!($manifest; []; $($($name)|+ => $root),+);
        $(
            impl $crate::AppEditor for $root {
                const MANIFEST: &'static str = APP_MANIFEST;
                const EDITORS: &'static [&'static str] = &[$(stringify!($name)),+];
            }
        )+
    };
}

/// `beui_app!`'s entries, one per editor name.
#[doc(hidden)]
#[macro_export]
macro_rules! __beui_app_entries {
    ($manifest:expr; [$($done:tt)*];) => {
        $crate::be_sdk::app!($manifest, { $($done)* });
    };
    ($manifest:expr; [$($done:tt)*]; $($name:ident)|+ => $root:ty $(, $($rest:tt)*)?) => {
        $crate::__beui_app_entries!(
            $manifest;
            [$($done)* $($name => $crate::BeuiApp<$root>,)+];
            $($($rest)*)?
        );
    };
}
