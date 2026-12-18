use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::HtmlInputElement;

use be_lib_ui_types::{DroppedFile, FileFilter, FilePick};
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};

pub(crate) fn open(request: FilePickRequest, answer: FilePickAnswer) {
    let done: Rc<dyn Fn(FilePick)> = Rc::new(move |pick| answer.clone().send(pick));
    if let Err(error) = show(&request.filter, done.clone()) {
        done(Err(error));
    }
}

fn show(filter: &FileFilter, done: Rc<dyn Fn(FilePick)>) -> Result<(), String> {
    let document = web_sys::window()
        .ok_or("no browser window is available")?
        .document()
        .ok_or("no browser document is available")?;
    let body = document.body().ok_or("the page has no body to attach to")?;
    let input: HtmlInputElement = document
        .create_element("input")
        .map_err(|error| format!("could not open a file picker: {}", describe(&error)))?
        .dyn_into()
        .map_err(|_| "could not open a file picker".to_owned())?;
    input.set_type("file");
    input.set_accept(&accept(filter));
    let _ = input.style().set_property("display", "none");
    body.append_child(&input)
        .map_err(|error| format!("could not open a file picker: {}", describe(&error)))?;

    let slot = Rc::new(RefCell::new(Some((done, input.clone()))));
    let chosen = slot.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || {
        let Some((done, input)) = chosen.borrow_mut().take() else {
            return;
        };
        input.remove();
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            done(Ok(None));
            return;
        };
        done(Ok(Some(kept(file))));
    });
    let cancelled = slot.clone();
    let on_cancel = Closure::<dyn FnMut()>::new(move || {
        if let Some((done, input)) = cancelled.borrow_mut().take() {
            input.remove();
            done(Ok(None));
        }
    });
    for (event, listener) in [("change", &on_change), ("cancel", &on_cancel)] {
        input
            .add_event_listener_with_callback(event, listener.as_ref().unchecked_ref())
            .map_err(|error| format!("could not open a file picker: {}", describe(&error)))?;
    }

    on_change.forget();
    on_cancel.forget();

    input.click();
    Ok(())
}

fn accept(filter: &FileFilter) -> String {
    let mime_types = filter.mime_types.iter().cloned();
    let extensions = filter.extensions.iter().map(|end| format!(".{end}"));
    mime_types.chain(extensions).collect::<Vec<_>>().join(",")
}

/// The file picked, kept as the browser's `File`, which is read a range at a time.
fn kept(file: web_sys::File) -> DroppedFile {
    DroppedFile {
        name: file.name(),
        path: None,
        bytes: None,
        kept: Some(crate::kept::keep(file)),
    }
}

fn describe(error: &JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(error, &"message".into())
                .ok()?
                .as_string()
        })
        .unwrap_or_else(|| format!("{error:?}"))
}
