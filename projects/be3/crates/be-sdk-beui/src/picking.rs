use std::cell::RefCell;
use std::rc::Rc;

use be_sdk::{BlockFilter, BlockParent, BlockPick, Failure, PickedBlock};
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Pos2, Rect, Vec2};

use crate::popover::{ChildPopover, Face, Popovers, Shown};
use crate::{ChildState, Editor, SubregionContent};

const UNSIZED: Vec2 = Vec2::new(256.0, 320.0);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PickAnchor {
    #[default]
    Centre,
    Rect(Rect),
    /// A point of the frame that moves, such as one of a canvas as it pans.
    Point(Memo<Pos2>),
    Node(NodeRef),
}

impl From<Rect> for PickAnchor {
    fn from(rect: Rect) -> Self {
        Self::Rect(rect)
    }
}

impl From<Option<Rect>> for PickAnchor {
    fn from(rect: Option<Rect>) -> Self {
        rect.map_or(Self::Centre, Self::Rect)
    }
}

impl From<Memo<Pos2>> for PickAnchor {
    fn from(point: Memo<Pos2>) -> Self {
        Self::Point(point)
    }
}

impl From<NodeRef> for PickAnchor {
    fn from(node: NodeRef) -> Self {
        Self::Node(node)
    }
}

impl PickAnchor {
    pub(crate) fn reopens(self, open: Self) -> bool {
        matches!(self, Self::Node(_)) && self == open
    }
}

impl From<&NodeRef> for PickAnchor {
    fn from(node: &NodeRef) -> Self {
        Self::Node(*node)
    }
}

type Answer = Box<dyn FnOnce(PickedBlock)>;

#[derive(Clone)]
pub(crate) struct Picking(Rc<Asked>);

struct Asked {
    serial: u64,
    filter: BlockFilter,
    parent: BlockParent,
    anchor: PickAnchor,
    touch: bool,
    answer: RefCell<Option<Answer>>,
}

impl PartialEq for Picking {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Picking {
    pub(crate) fn new(
        serial: u64,
        filter: BlockFilter,
        parent: BlockParent,
        anchor: PickAnchor,
        touch: bool,
        answer: Answer,
    ) -> Self {
        Self(Rc::new(Asked {
            serial,
            filter,
            parent,
            anchor,
            touch,
            answer: RefCell::new(Some(answer)),
        }))
    }

    pub(crate) fn serial(&self) -> u64 {
        self.0.serial
    }

    pub(crate) fn anchor(&self) -> PickAnchor {
        self.0.anchor
    }

    pub(crate) fn asks_for(&self, filter: &BlockFilter) -> bool {
        self.0.filter == *filter
    }

    pub(crate) fn answer(&self, editor: &Editor, answer: BlockPick) {
        let Some(answer_with) = self.0.answer.borrow_mut().take() else {
            return;
        };
        if let Err(failure) = &answer {
            editor
                .host()
                .report_failure(format!("The block could not be picked. {failure}"));
        }
        if let Ok(Some(block)) = answer {
            answer_with(block);
        }
    }
}

#[component]
pub(crate) fn Pickers(editor: Editor) -> NodeId {
    let picking = editor.picking();
    view! {
        <Layers>
            <Keyed
                value={picking}
                key={|picking: &Picking| picking.serial()}
                fallback=()
            >|picking: ReadSignal<Picking>|
                <PickerPopover editor picking={picking.get_untracked()} />
            </Keyed>
            <Popovers editor />
        </Layers>
    }
}

#[component]
fn PickerPopover(editor: Editor, picking: Picking) -> NodeId {
    let sheet = picking.0.touch || crate::phone_layout().get_untracked();
    let serial = picking.serial();
    let content = SubregionContent::Picker {
        filter: picking.0.filter.clone(),
        parent: picking.0.parent,
    };
    let remembered = editor.picker_size();
    let size = create_signal(remembered.unwrap_or(UNSIZED));
    let sized = create_signal(remembered.is_some());
    let card = create_signal(false);
    let face = create_memo(move || match card.get() {
        true => Face::Card,
        false => Face::Bare,
    });
    let shown = create_memo(move || size.get());
    let answered = create_signal(false);
    let picked = picking.clone();
    let on_state = Callback::new(move |state: ChildState| {
        let wanted = state
            .said
            .intrinsic
            .filter(|size| size.x > 0.0 && size.y > 0.0);
        if let Some(wanted) = wanted
            && !sheet
            && size.get_untracked() != wanted
        {
            editor.remember_picker_size(wanted);
            size.set(wanted);
        }
        if wanted.is_some() && !sized.get_untracked() {
            sized.set(true);
        }
        let carded = state.card && !sheet;
        card.set(carded);
        if let Some(error) = state.error.clone() {
            return editor.finish_pick(serial, Err(Failure::Failed(error)));
        }
        if let Some(answer) = state.picked {
            // What was picked is there at once; its sheet stays until it has slid out.
            match sheet && state.answer.is_none() {
                true => {
                    picked.answer(&editor, answer);
                    answered.set(true);
                }
                false => editor.finish_pick(serial, answer),
            }
        }
    });
    // The sheet of an app nobody sees any more (what was picked opened in its place) does not
    // slide.
    let paused = paused();
    create_effect(move || {
        if answered.get() && paused.is_some_and(|paused| paused.get()) {
            editor.finish_pick(serial, Ok(None));
        }
    });
    view! {
        <ChildPopover
            editor
            content
            anchor={picking.0.anchor}
            shown={match sheet {
                true => Shown::Sheet,
                false => Shown::Anchored,
            }}
            face
            size={shown}
            sized={sized}
            testing="picker.child"
            on_state
            on_dismiss={move || editor.finish_pick(serial, Ok(None))}
        />
    }
}
