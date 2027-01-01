//! The dictionary staged beside the apps, which the root reads once, for its own text and for what
//! its apps ask of it: on the web that downloads it, so no server learns what is looked up.

use std::cell::RefCell;
use std::rc::Rc;

use be_lib_dictionary::Dictionary;
use be_lib_ui_types::Definitions;
use be_sdk_manifest::staged;

thread_local! {
    static READ: RefCell<Option<Rc<Dictionary>>> = const { RefCell::new(None) };
}

/// What the dictionary says of `text`, or why it can't be read: it is then read again for the next.
pub async fn look_up(text: String) -> Result<Definitions, String> {
    let read = READ.with_borrow(Clone::clone);
    let dictionary = match read {
        Some(dictionary) => dictionary,
        None => {
            let read = Rc::new(Dictionary::read(&crate::staged::file(staged::DICTIONARY).await?)?);
            READ.set(Some(Rc::clone(&read)));
            read
        }
    };
    dictionary.look_up(&text)
}
