use std::cell::RefCell;
use std::rc::Rc;

use be_sdk::{BlockFilter, BlockParent, BlockPick, Failure, PickedBlock};
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Pos2, Rect, Vec2};

use crate::editor::state;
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
    /// Whether the same ask again closes the picker: its button pressed again, or its key.
    pub(crate) fn reopens(self, open: Self) -> bool {
        matches!(self, Self::Node(_) | Self::Centre) && self == open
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

    pub(crate) fn answer(&self, editor: Editor, answer: BlockPick) {
        let Some(answer_with) = self.0.answer.borrow_mut().take() else {
            return;
        };
        if let Err(failure) = &answer {
            editor.report_failure(format!("The block could not be picked. {failure}"));
        }
        if let Ok(Some(block)) = answer {
            answer_with(block);
        }
    }
}

#[component]
pub(crate) fn Pickers(editor: Editor) -> NodeId {
    let picking = state(editor).picking.read_only();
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
    let remembered = state(editor).picker_size.get();
    let size = create_signal(remembered.unwrap_or(UNSIZED));
    let sized = create_signal(remembered.is_some());
    let card = create_signal(false);
    let face = create_memo(move || match card.get() {
        true => Face::Card,
        false => Face::Bare,
    });
    let shown = create_memo(move || size.get());
    // Once its card showed and is gone, what was chosen in it is being made.
    let chosen = create_signal(false);
    let picked = picking.clone();
    let on_state = Callback::new(move |child: ChildState| {
        let wanted = child
            .said
            .intrinsic
            .filter(|size| size.x > 0.0 && size.y > 0.0);
        if let Some(wanted) = wanted
            && !sheet
            && size.get_untracked() != wanted
        {
            state(editor).picker_size.set(Some(wanted));
            size.set(wanted);
        }
        if wanted.is_some() && !sized.get_untracked() {
            sized.set(true);
        }
        let carded = child.card && !sheet;
        chosen.set(!carded && (chosen.get_untracked() || card.get_untracked()));
        card.set(carded);
        if let Some(error) = child.error.clone() {
            return state(editor).finish_pick(serial, Err(Failure::Failed(error)));
        }
        if let Some(answer) = child.picked {
            // What was picked is there at once; its sheet stays until it has slid out.
            match sheet && child.answer.is_none() {
                true => picked.answer(editor, answer),
                false => state(editor).finish_pick(serial, answer),
            }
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
            on_dismiss={move || {
                if !chosen.get_untracked() {
                    state(editor).finish_pick(serial, Ok(None));
                }
            }}
        />
    }
}
