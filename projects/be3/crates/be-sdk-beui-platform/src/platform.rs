use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::platform::PlatformHandle;
use be_sdk::Editor;
use be_sdk::accesskit::TreeUpdate;
use be_sdk::toolkit::Toolkit;

/// The editor whose view last took input, by which beui reaches its platform.
pub(crate) struct HostPlatform(pub(crate) Option<Editor>);

impl PlatformHandle for HostPlatform {
    /// Copies the clip whole, since the host never asks the editor back for a representation.
    fn copy(&mut self, clip: Clip) {
        let Some(editor) = self.0 else {
            return;
        };
        let copying = Toolkit::of(editor).copying();
        clip.rendered(move |items| {
            if !items.is_empty() {
                copying.copied(items);
            }
        });
    }

    fn paste(&mut self, _formats: &[String], answer: PasteAnswer) {
        if let Some(editor) = self.0 {
            editor.request_paste();
        }
        drop(answer);
    }

    /// Opens it through the host, which says itself what it could not open.
    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        let Some(editor) = self.0 else {
            return Err(Unopened::Failed("It runs in no editor.".to_owned()));
        };
        editor.then(editor.open_url(url), |_| {});
        Ok(())
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn delivers_paste_shortcut(&self) -> bool {
        true
    }

    fn publish_accessibility(&mut self, _tree: &mut dyn FnMut() -> TreeUpdate) {}

    /// An app picks a file through its editor (be-sdk's `Editor::pick_file`), which the host
    /// stores in the editor's block rather than copy it into the app: beui's picker, which
    /// hands over the bytes, is refused.
    fn pick_file(&mut self, _: FilePickRequest, answer: FilePickAnswer) {
        answer.send(Err(PICK_THROUGH_THE_EDITOR.to_owned()));
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        if let Some(editor) = self.0 {
            let asked = editor.save_file(request.file);
            editor.then(asked, move |save| answer.send(save));
        }
    }
}

/// Why beui's file picker is refused under an app (`Platform::pick_file`).
const PICK_THROUGH_THE_EDITOR: &str = "an app picks a file through its editor (Editor::pick_file)";
