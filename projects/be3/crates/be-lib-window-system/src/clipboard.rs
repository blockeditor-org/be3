use be_lib_ui_types::clipboard::ClipItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteRequest {
    Asked,
    /// Ctrl+V, or Ctrl+Shift+V when `plain`: plain text only.
    Shortcut {
        plain: bool,
    },
    Typed,
}

/// Where what is read of the clipboard goes, or a clip with nothing in it once nothing is.
pub struct PasteAnswer {
    sender: std::sync::mpsc::Sender<ClipItem>,
    waker: Option<crate::app::Waker>,
}

impl PasteAnswer {
    pub fn new(
        sender: std::sync::mpsc::Sender<ClipItem>,
        waker: Option<crate::app::Waker>,
    ) -> Self {
        Self { sender, waker }
    }

    pub fn send(self, pasted: Option<ClipItem>) {
        let _ = (self.sender).send(pasted.unwrap_or_else(|| ClipItem::text("")));
        if let Some(waker) = &self.waker {
            waker.wake();
        }
    }
}

/// A read of the clipboard by the program itself (`Context::read_clipboard`).
pub struct ClipboardRead {
    pub formats: Vec<String>,
    answer: Box<dyn FnOnce(Option<ClipItem>)>,
}

impl ClipboardRead {
    pub fn new(formats: Vec<String>, answer: impl FnOnce(Option<ClipItem>) + 'static) -> Self {
        Self {
            formats,
            answer: Box::new(answer),
        }
    }

    pub fn answer(self, item: Option<ClipItem>) {
        (self.answer)(item);
    }
}
