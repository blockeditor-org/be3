use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_sdk::shell::Shell;
use be_sdk::{BlockFilter, BlockParent, BlockPick, ChildId, Failure, PickedBlock};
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
    /// The control pressed to run the action it opens in answer to.
    Control(Control),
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
    /// Where what the action that is running opens hangs: from the control pressed to run it, else
    /// from the editor's tab, or where its placer put it.
    pub fn of_action(editor: Editor) -> Self {
        match run_by() {
            Some(control) => Self::Control(control),
            None => editor.frame_anchor().current().into(),
        }
    }

    /// Whether the same ask again closes the picker: its button pressed again, or its key.
    pub(crate) fn reopens(self, open: Self) -> bool {
        match (self, open) {
            (Self::Control(control), Self::Control(open)) => control.is(open),
            (Self::Node(_) | Self::Centre, open) => self == open,
            _ => false,
        }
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
    /// The picker while it makes a block, which answers a dismissal itself once that is there.
    making: Cell<Option<ChildId>>,
    /// Whether its picker is open: asked to close, it is no longer the open one, though it stays
    /// until it answered.
    open: Cell<Option<Signal<bool>>>,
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
            making: Cell::new(None),
            open: Cell::new(None),
        }))
    }

    pub(crate) fn serial(&self) -> u64 {
        self.0.serial
    }

    pub(crate) fn anchor(&self) -> PickAnchor {
        self.0.anchor
    }

    pub(crate) fn closing(&self) -> bool {
        let open = self.0.open.get();
        open.is_some_and(|open| !open.get_untracked())
    }

    /// Asks the picker to close if it makes a block, which it answers with first: whether it does.
    pub(crate) fn closes_itself(&self, editor: Editor) -> bool {
        let Some(child) = self.0.making.get() else {
            return false;
        };
        if let Some(open) = self.0.open.get()
            && open.get_untracked()
        {
            open.set(false);
            Shell::of(editor).dismiss_child(child);
        }
        true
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
    let key = |picking: &Picking| picking.serial();
    view! {
        <Layers>
            <ForEach value={picking} key>|picking: ReadSignal<Picking>|
                <PickerPopover editor picking={picking.get_untracked()} />
            </ForEach>
            <Popovers editor />
        </Layers>
    }
}

#[component]
fn PickerPopover(editor: Editor, picking: Picking) -> NodeId {
    let sheet = picking.0.touch || crate::phone_layout().get_untracked();
    let serial = picking.serial();
    let open = create_signal(true);
    picking.0.open.set(Some(open));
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
    let picked = picking.clone();
    let on_state = Callback::new(move |child: ChildState| {
        let making = child.child.filter(|_| child.said.handles_dismiss);
        picked.0.making.set(making);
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
        } else if child.answer.is_some() {
            // Dismissed as what it made failed, it closed with nothing picked.
            state(editor).finish_pick(serial, Ok(None));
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
            open
            testing="picker.child"
            on_state
            on_dismiss={move || state(editor).dismiss_pick(serial)}
        />
    }
}
