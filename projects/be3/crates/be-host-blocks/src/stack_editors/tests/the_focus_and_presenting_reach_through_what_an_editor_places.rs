use be_host_stack::instance::Editors as _;
use be_sdk_api::{EditorState, Focus};
use be_wasm_stack_api::{OpenedIn, ShownPreview};

use super::*;

const APP: u64 = 7;
const TYPE: Uuid = Uuid::from_u128(1);

/// The focus is where the shell says, on into the child it places showing that block that says
/// a block of its own; and what an editor that presents places is presented, the rest not.
#[test]
fn the_focus_and_presenting_reach_through_what_an_editor_places() {
    let mut editors = StackEditors::default();
    let app: Arc<AppManifest> = Arc::new(app());
    let mut forwarded = Forwarded::with_host(
        &app,
        InstanceHost::new(
            APP,
            Rc::clone(&editors.raised),
            Rc::clone(&editors.hosting),
            editors.services.clone(),
            editors.shared.clone(),
        ),
    );
    let block = |editor: u64| Uuid::from_u128(u128::from(editor) + 100);
    let (shell, canvas, text) = (1, 2, 3);
    for editor in [shell, canvas, text] {
        let shown = EditorBlock {
            id: block(editor),
            block_type: TYPE,
            view_block: None,
        };
        forwarded.open(
            EditorInstanceId(editor),
            InstanceRole::Editor(Uuid::nil(), shown),
            Uuid::nil(),
            &Arc::new(AppCatalog::default()),
        );
        editors.opened.insert(
            (APP, editor),
            Opened {
                app: Arc::clone(&app),
                editor: Uuid::nil(),
                block: Some(block(editor)),
            },
        );
    }
    forwarded.set_shell(EditorInstanceId(shell));
    editors.served.insert(APP, forwarded);
    let places = |editors: &mut StackEditors, placer, child: Option<u64>| {
        let children = child.map(|child| ShownChild {
            child: 1,
            shows: None,
            window: None,
            shown_in: Some(OpenedIn {
                instance: APP,
                editor: child,
            }),
            active: true,
            error: None,
            preview: ShownPreview::None,
            picture: None,
            room: None,
            frame: Vec::new(),
        });
        editors.show_children(APP, placer, 0, children.into_iter().collect(), None);
    };
    let says = |editors: &mut StackEditors, editor, focus: Option<u64>, presents| {
        let state = EditorState {
            focus: focus.map(|focused| Focus {
                block_id: Some(block(focused).into_bytes()),
                block_type: TYPE.into_bytes(),
                editor: None,
                via: Vec::new(),
            }),
            presents,
            ..EditorState::default()
        };
        editors.report_editor(
            APP,
            editor,
            be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(&state),
        );
    };
    let focused = |editors: &StackEditors| {
        let focus = editors.shared.focus.borrow();
        focus.as_ref().and_then(|focus| focus.block_id)
    };
    let presented = |editors: &StackEditors| {
        [shell, canvas, text].map(|editor| {
            let blocks = &editors.served[&APP].serving.blocks;
            blocks[&EditorInstanceId(editor)].state.presented
        })
    };

    places(&mut editors, shell, Some(canvas));
    places(&mut editors, canvas, Some(text));
    says(&mut editors, canvas, Some(text), false);
    assert_eq!(focused(&editors), None, "the shell says none");
    says(&mut editors, shell, Some(canvas), false);
    assert_eq!(focused(&editors), Some(block(text).into_bytes()));
    says(&mut editors, canvas, None, true);
    assert_eq!(focused(&editors), Some(block(canvas).into_bytes()));
    assert_eq!(presented(&editors), [false, false, true]);

    places(&mut editors, canvas, None);
    assert_eq!(
        presented(&editors),
        [false; 3],
        "placed no more, it is presented no more"
    );
    places(&mut editors, canvas, Some(text));
    says(&mut editors, canvas, None, false);
    assert_eq!(
        presented(&editors),
        [false; 3],
        "the canvas presents no more"
    );
}
