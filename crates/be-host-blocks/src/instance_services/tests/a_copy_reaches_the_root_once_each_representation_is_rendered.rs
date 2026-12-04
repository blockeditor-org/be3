use be_sdk_api::OfferedClipItem;
use be_sdk_api::clipboard::ClipBody;
use be_sdk_api::shell_types::ClipOffer;

use super::*;

fn body(data: &[u8]) -> ClipBody {
    ClipBody {
        data: data.to_vec(),
        refs: Vec::new(),
    }
}

/// What an editor of the stack's instance copied reaches its root whole: a representation it
/// offered without a body is rendered first, and the copy goes once each answered, without one
/// the editor had none of; a newer copy takes the place of one not handed on yet.
#[test]
fn a_copy_reaches_the_root_once_each_representation_is_rendered() {
    let services = Services::default();
    let editor = EditorInstanceId(3);
    let offer = |serial| ClipOffer {
        serial,
        items: vec![
            OfferedClipItem {
                format: "text/plain".to_owned(),
                body: Some(body(b"plain")),
            },
            OfferedClipItem {
                format: "text/html".to_owned(),
                body: None,
            },
            OfferedClipItem {
                format: "image/png".to_owned(),
                body: None,
            },
        ],
    };
    services.offer(editor, offer(1));
    services.offer(editor, offer(2));
    let (from, offered) = services.take_offer().expect("a copy to render");
    assert_eq!((from, offered.serial), (editor, 2), "the newest");
    assert!(services.take_offer().is_none());

    services.copying(editor, offered.items, [(10, 1), (11, 2)]);
    services.rendered(editor, 10, Some(body(b"<b>html</b>")));
    assert!(
        services.take(usize::MAX).is_empty(),
        "the png is not rendered yet"
    );
    services.rendered(EditorInstanceId(4), 11, Some(body(b"not this editor's")));
    assert!(services.take(usize::MAX).is_empty());
    services.rendered(editor, 11, None);
    let asked = services.take(usize::MAX);
    let [(_, copied_by, Asked::Copy(items))] = asked.as_slice() else {
        panic!("one copy, got {asked:?}");
    };
    assert_eq!(*copied_by, editor);
    assert_eq!(
        items
            .iter()
            .map(|item| (item.format.as_str(), item.data.as_slice()))
            .collect::<Vec<_>>(),
        [
            ("text/plain", &b"plain"[..]),
            ("text/html", &b"<b>html</b>"[..])
        ],
        "the png it had none of left out"
    );

    services.copying(editor, offer(3).items, []);
    let asked = services.take(usize::MAX);
    assert!(
        matches!(asked.as_slice(), [(_, _, Asked::Copy(items))] if items.len() == 1),
        "with nothing to render it goes at once, its rendered representations only"
    );
}
