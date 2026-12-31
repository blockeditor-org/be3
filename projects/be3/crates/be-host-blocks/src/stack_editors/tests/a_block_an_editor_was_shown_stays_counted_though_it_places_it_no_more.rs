use be_host_stack::instance::Editors as _;
use be_wasm_stack_api::{GivenOf, OpenedIn, ShownBlock, ShownPreview};

use super::*;

const APP: u64 = 7;
const EDITOR: u64 = 1;

/// The frame its picture is taken of may be from before the block went from it.
#[test]
fn a_block_an_editor_was_shown_stays_counted_though_it_places_it_no_more() {
    let mut editors = StackEditors::default();
    let app: Arc<AppManifest> = Arc::new(app());
    let mut served = ServedApp::with_host(
        &app,
        InstanceHost::new(
            APP,
            Rc::clone(&editors.raised),
            Rc::clone(&editors.hosting),
            editors.services.clone(),
            editors.shared.clone(),
        ),
    );
    let [own, other] = [1, 2].map(Uuid::from_u128);
    let shown = EditorBlock {
        id: own,
        block_type: Uuid::nil(),
        view_block: None,
    };
    served.open(
        EditorInstanceId(EDITOR),
        InstanceRole::Editor(Uuid::nil(), shown),
        Device::default(),
    );
    served.count_given(EditorInstanceId(EDITOR));
    editors.served.insert(APP, served);
    let mut given_with = |blocks: &[Uuid]| -> Option<Vec<GivenOf>> {
        let children = blocks.iter().zip(1..).map(|(block, child)| ShownChild {
            child,
            shows: Some(Shown::Block(ShownBlock {
                block: *block,
                editor: None,
                view_block: None,
            })),
            window: None,
            shown_in: None,
            active: false,
            taken_back: None,
            error: None,
            reopens: false,
            preview: ShownPreview::View,
            picture: None,
            given: None,
            room: None,
            card: false,
            frame: Vec::new(),
        });
        editors.show_children(APP, EDITOR, 0, children.collect(), None);
        let given = editors.given(OpenedIn {
            instance: APP,
            editor: EDITOR,
        })?;
        Some(given.into_iter().map(|given| given.of).collect())
    };
    assert_eq!(given_with(&[own]), Some(Vec::new()), "its own is its own");
    assert_eq!(given_with(&[other]), Some(vec![GivenOf::Content(other)]));
    assert_eq!(given_with(&[]), Some(vec![GivenOf::Content(other)]));
}
