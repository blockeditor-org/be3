use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::platform::PlatformHandle;
use be_sdk::EditorHost;
use be_sdk::accesskit::TreeUpdate;
use be_sdk::surface::Surface;

/// The host of the editor whose view last took input, as beui's platform.
pub(crate) struct HostPlatform<'a>(pub(crate) Option<&'a EditorHost>);

impl PlatformHandle for HostPlatform<'_> {
    /// Copies the clip whole, since the host never asks the editor back for a representation.
    fn copy(&mut self, clip: Clip) {
        let Some(host) = self.0 else {
            return;
        };
        let copying = Surface::of(host.clone()).copying();
        clip.rendered(move |items| {
            if !items.is_empty() {
                copying.copied(items);
            }
        });
    }

    fn paste(&mut self, _formats: &[String], answer: PasteAnswer) {
        if let Some(host) = self.0 {
            host.request_paste();
        }
        drop(answer);
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn delivers_paste_shortcut(&self) -> bool {
        true
    }

    fn publish_accessibility(&mut self, _tree: &mut dyn FnMut() -> TreeUpdate) {}

    /// An app picks a file through its editor (be-sdk's `Host::pick_file`), which the host
    /// stores in the editor's block rather than copy it into the app: beui's picker, which
    /// hands over the bytes, is refused.
    fn pick_file(&mut self, _: FilePickRequest, answer: FilePickAnswer) {
        answer.send(Err(PICK_THROUGH_THE_EDITOR.to_owned()));
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        if let Some(host) = self.0 {
            let asked = host.save_file(request.file);
            host.then(asked, move |save| answer.send(save));
        }
    }
}

/// Why beui's file picker is refused under an app (`Platform::pick_file`).
const PICK_THROUGH_THE_EDITOR: &str = "an app picks a file through its editor (Host::pick_file)";
