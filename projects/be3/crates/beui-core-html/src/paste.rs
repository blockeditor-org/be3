//! Paste listeners: a DOM paste bubbles from the focused element outward, and the nearest
//! listener whose formats the clip offers takes it and stops it, as natively
//! (`beui_core::paste`).

use std::cell::RefCell;
use std::rc::Rc;

use beui_tree::reactive::Callback;
use beui_types::{ClipItem, NodeRef};

/// What one listener takes: its formats, preferred first, while the focus is in `node`.
pub struct PasteListener {
    pub node: NodeRef,
    pub formats: RefCell<Vec<String>>,
    pub on_paste: Callback<ClipItem>,
}

/// Listens for pastes into `listener.node` for as long as the current scope lives.
pub fn listen(listener: Rc<PasteListener>) {
    #[cfg(target_arch = "wasm32")]
    web::listen(listener);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = listener;
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use std::rc::Rc;

    use beui_types::ClipItem;
    use beui_types::clipboard::formats;
    use wasm_bindgen::JsCast;

    use super::PasteListener;
    use crate::dom::Listener;

    pub(super) fn listen(listener: Rc<PasteListener>) {
        let attached: RefCell<Option<(web_sys::EventTarget, Listener)>> = RefCell::default();
        crate::frame::on_layout(Rc::new(move || {
            let wanted: Option<web_sys::EventTarget> = listener
                .node
                .try_get()
                .and_then(crate::dom::dom)
                .map(Into::into);
            let mut attached = attached.borrow_mut();
            if attached.as_ref().map(|(held, _)| held) == wanted.as_ref() {
                return false;
            }
            *attached = wanted.map(|wanted| {
                let listener = Rc::clone(&listener);
                let listening =
                    crate::dom::listen(&wanted, "paste", false, move |event: web_sys::Event| {
                        take(&listener, &event)
                    });
                (wanted, listening)
            });
            false
        }));
    }

    /// Takes a paste this listener's formats are offered, leaving any other to bubble on.
    fn take(listener: &PasteListener, event: &web_sys::Event) {
        if listener.on_paste.is_empty() {
            return;
        }
        let Some(data) = event
            .dyn_ref::<web_sys::ClipboardEvent>()
            .and_then(web_sys::ClipboardEvent::clipboard_data)
        else {
            return;
        };
        let taken = listener.formats.borrow().clone();
        if taken.is_empty() {
            return;
        }
        let text = data
            .get_data("text")
            .ok()
            .map(be_lib_window_system::clip::text_from_system);
        let ours = crate::page::held(text.as_deref()).filter(|clip| {
            clip.formats()
                .any(|format| taken.iter().any(|t| t == format))
        });
        // Read while the event lasts: a held clip whose every
        // representation fails to render falls back to it.
        let transferred = pasted(&data, &taken);
        let on_paste = listener.on_paste;
        if let Some(clip) = ours {
            handled(event);
            return clip.resolve(&taken, move |item| match item {
                Some(item) => {
                    on_paste.call(item);
                    beui_reactive::flush();
                }
                None => {
                    if let Some(transferred) = transferred {
                        deliver(on_paste, transferred);
                    }
                }
            });
        }
        let Some(transferred) = transferred else {
            return;
        };
        handled(event);
        deliver(on_paste, transferred);
    }

    fn handled(event: &web_sys::Event) {
        event.prevent_default();
        event.stop_propagation();
    }

    enum Pasted {
        Now(ClipItem),
        File(String, web_sys::File),
    }

    /// The first of `taken` that a paste's `data` holds: a file of that type, or text
    /// under it. be3's own formats are skipped: a paste event's `DataTransfer` never
    /// carries the browser's custom `web ` formats, which only the async clipboard reads;
    /// a clip this page copied answers them from `page::held` before this is asked.
    fn pasted(data: &web_sys::DataTransfer, taken: &[String]) -> Option<Pasted> {
        taken
            .iter()
            .filter(|format| !formats::is_be3(format))
            .find_map(|format| {
                let files = data.files()?;
                let file = (0..files.length())
                    .filter_map(|index| files.get(index))
                    .find(|file| file.type_() == *format);
                if let Some(file) = file {
                    return Some(Pasted::File(format.clone(), file));
                }
                let text = data.get_data(format).ok().filter(|text| !text.is_empty())?;
                let text = match format.as_str() {
                    formats::TEXT => be_lib_window_system::clip::text_from_system(text),
                    _ => text,
                };
                Some(Pasted::Now(ClipItem::new(
                    format.clone(),
                    text.into_bytes(),
                )))
            })
    }

    fn deliver(on_paste: beui_tree::reactive::Callback<ClipItem>, pasted: Pasted) {
        match pasted {
            Pasted::Now(item) => on_paste.call(item),
            Pasted::File(format, file) => read_file(file, move |data| {
                on_paste.call(ClipItem::new(format, data));
                beui_reactive::flush();
            }),
        }
        beui_reactive::flush();
    }

    fn read_file(file: web_sys::File, done: impl FnOnce(Vec<u8>) + 'static) {
        let Ok(reader) = web_sys::FileReader::new() else {
            return;
        };
        let read = reader.clone();
        let on_load = wasm_bindgen::closure::Closure::once_into_js(move || {
            if let Ok(result) = read.result() {
                done(js_sys::Uint8Array::new(&result).to_vec());
            }
        });
        reader.set_onloadend(Some(on_load.unchecked_ref()));
        let _ = reader.read_as_array_buffer(&file);
    }
}
