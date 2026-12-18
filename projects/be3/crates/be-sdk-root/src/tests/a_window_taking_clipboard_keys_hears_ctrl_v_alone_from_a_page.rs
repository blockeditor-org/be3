use be_lib_ui_types::ClipItem;
use be_lib_ui_types::input::{Input, Keystroke};

use super::*;

fn press(key: be_lib_ui_types::Key) -> Input {
    Input::Key(Keystroke {
        key: Some(key),
        pressed: true,
        repeat: false,
        evdev: None,
        text: None,
    })
}

/// A page delivers Ctrl+V as a paste of its own: a window that takes the clipboard's keys (a
/// terminal's) hears the chord alone, while one that does not, or Ctrl+Shift+V, gets the paste.
#[test]
fn a_window_taking_clipboard_keys_hears_ctrl_v_alone_from_a_page() {
    let paste = Input::Paste(ClipItem::text("pasted"));
    let piece = Input::PastePiece(ClipItem::text("past"));
    let terminal = (1_u64, 7_u32);
    let mut owned = None;
    let mut kept = |input: &Input, shortcut, takes| {
        page_paste_kept(&mut owned, terminal, input, shortcut, || takes)
    };

    // Ctrl+V on a terminal: the key goes, its paste (in pieces too) does not.
    assert!(kept(&press(be_lib_ui_types::Key::V), Some(false), true));
    assert!(
        !kept(&piece, None, true),
        "the paste's pieces are not the terminal's"
    );
    assert!(
        !kept(&paste, None, true),
        "the page's paste is not the terminal's"
    );
    // A paste after that (the browser's menu) reaches it.
    assert!(kept(&paste, None, true));

    // Ctrl+Shift+V lets the page's paste through, as without a root.
    assert!(kept(&press(be_lib_ui_types::Key::V), Some(true), true));
    assert!(kept(&paste, None, true));

    // Another key between the chord and a paste ends what the chord held back.
    assert!(kept(&press(be_lib_ui_types::Key::V), Some(false), true));
    assert!(kept(&press(be_lib_ui_types::Key::A), None, true));
    assert!(kept(&paste, None, true));

    // A window that does not take the clipboard's keys gets the paste of its Ctrl+V.
    assert!(kept(&press(be_lib_ui_types::Key::V), Some(false), false));
    assert!(kept(&paste, None, false));
}
