use std::cell::Cell;
use std::rc::Rc;

use be_lib_geometry::{Rect, Rotation, Vec2};
use be_lib_parts::WrittenContent;
use be_sdk_api::shell_types::{
    ActionOf, ActionRun, CopiedItems, DragOver, DragStart, ShellMessage,
};
use be_sdk_api::{
    ChildContent, ChildId, ChildPlacement, ClipItem, EditorCapabilities, EditorInstanceId, View,
    ViewId, ViewState,
};
use uuid::Uuid;

use crate::host::{Host, Identity};
use crate::live::Subject;
use crate::{Editor, Live, Module, Subscription, Waker};

/// What the editor hears of drags (`Toolkit::take_drags`).
#[derive(Clone, Debug, PartialEq)]
pub enum DragHeard {
    /// Something is dragged over one of its views, or dropped there, which it answers with
    /// `answer_drop` in that frame, if it takes it; none once it left.
    Over(Option<DragOver>),
    /// What it dragged out of itself (`Toolkit::drag`) is carried no more: another editor
    /// took it, or it was put down.
    Ended { taken: bool },
}

/// A copy an editor started (`Toolkit::copying`).
pub struct Copying {
    host: Host,
    copy: u64,
}

impl Copying {
    /// Puts `items` on the clipboard, representations of the same content, richest first,
    /// unless something else was copied since.
    pub fn copied(self, items: Vec<ClipItem>) {
        let copy = self.copy;
        self.host
            .tell(ShellMessage::Copy(CopiedItems { copy, items }));
    }
}

/// How a toolkit has be-sdk run what an app sets: be-sdk-beui says so as it opens an editor.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// Answers with what runs a callback set now: while what sets it lives, and as nothing that
    /// hears of what the callback reads.
    pub scope: fn() -> Rc<dyn Fn(&dyn Fn())>,
    /// Takes in what a callback changed, before the next is told.
    pub settle: fn(),
    /// Whether changes may be told as they come, and not only in an editor's turn.
    pub ready: fn() -> bool,
}

thread_local! {
    static HOOKS: Cell<Hooks> = const {
        Cell::new(Hooks {
            scope: || Rc::new(|run: &dyn Fn()| run()),
            settle: || {},
            ready: || true,
        })
    };
}

impl Hooks {
    /// Has the app run its callbacks so, those of all its editors.
    pub fn install(self) {
        HOOKS.set(self);
    }
}

pub(crate) fn hooks() -> Hooks {
    HOOKS.get()
}

/// What draws an editor tells the host of its frame, and hears for it: be-sdk-beui does, and an
/// app that draws itself.
#[derive(Clone, Copy)]
pub struct Toolkit(pub(crate) Editor);

impl Toolkit {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    /// Has the editor take another turn, and frame, once woken.
    pub fn waker(&self) -> Waker {
        self.0.host().waker.clone()
    }

    /// The instance it is an editor of, none until it has one.
    pub fn instance(&self) -> Option<EditorInstanceId> {
        self.0.host().instance()
    }

    /// What the editors of its app share, none for one of no app, as in a test.
    pub fn module(&self) -> Option<Module> {
        self.0.host().module()
    }

    /// The type of the editor's block, none until it has one.
    pub fn block_type(&self) -> Option<Uuid> {
        self.0.host().block_type()
    }

    /// Replaces the content of `block` with `content`, which is written already.
    pub fn replace_written(&self, block: Uuid, block_type: Uuid, content: WrittenContent) {
        self.0.host().replace_written(block, block_type, content);
    }

    /// What the app's manifest says this editor can do (`editors.<name>.capabilities`), such as
    /// whether the host gives it a camera (`pan_and_zoom`).
    pub fn capabilities(&self) -> EditorCapabilities {
        self.0.host().capabilities()
    }

    pub fn in_view<R>(&self, view: View, within: impl FnOnce() -> R) -> R {
        let host = self.0.host();
        let held = host.showing.replace(Some(view));
        let done = within();
        host.showing.set(held);
        done
    }

    /// Which child the one showing `content` in the view drawn now is, before it is placed there:
    /// a second one of the same is another. `dock_tab` is the editor's own dock tab it is in the
    /// body of, by which it stays the same child whichever view shows that tab.
    pub fn next_child(&self, content: &ChildContent, dock_tab: Option<u64>) -> ChildId {
        let host = self.0.host();
        let view = host.shown_view().unwrap_or(ViewId::MAIN);
        let mut children = host.children.borrow_mut();
        children.identify(view, dock_tab, Identity::of(content))
    }

    /// Places a child in the view drawn now, on those placed before it.
    pub fn place_child(&self, mut placed: ChildPlacement) {
        let host = self.0.host();
        let view = host.shown_view().unwrap_or(ViewId::MAIN);
        let rotation = Rotation::new(placed.rect.center(), placed.rotation);
        placed.clip = placed.clip.intersect(rotation.bounds(placed.rect));
        placed.corner_radii = placed.corner_radii.map(|radius| radius.max(0.0));
        placed.opacity = placed.opacity.clamp(0.0, 1.0);
        for size in [&mut placed.intrinsic, &mut placed.fit]
            .into_iter()
            .flatten()
        {
            *size = size.max(Vec2::ZERO);
        }
        if !matches!(placed.content, ChildContent::Block { .. }) {
            placed.docks = None;
        }
        host.children.borrow_mut().place(view, placed);
    }

    /// The person asked to try this child again, whose app stopped on it too often
    /// (`ChildState::reopens`).
    pub fn reopen_child(&self, child: ChildId) {
        self.0.host().tell(ShellMessage::ReopenChild(child));
        self.0.host().changed();
    }

    /// The menu of the editor's view `view`, with the actions it names, whether or not the view
    /// describes them too (`Frame::actions`).
    pub fn set_menu(&self, view: ViewId, menu: ViewState) {
        let host = self.0.host();
        let mut menus = host.menus.borrow_mut();
        let held = menus.get(&view);
        if held.map_or(menu.menu.is_empty(), |held| *held == menu) {
            return;
        }
        match menu.menu.is_empty() {
            true => menus.remove(&view),
            false => menus.insert(view, menu),
        };
        drop(menus);
        host.menus_changed.set(true);
        host.changed();
    }

    /// Runs `run` with the view whose menu the person picked from, the id of what they picked and,
    /// in the points of its frame, the control outside it they pressed to, if one
    /// (`app-input.run-action`).
    pub fn on_menu_pick(
        &self,
        run: impl Fn((ViewId, String, Option<Rect>)) + 'static,
    ) -> Subscription {
        let toolkit = *self;
        let picked = move |(view, id, control): (ViewId, String, Option<Rect>)| {
            run((view, id, control.map(|rect| rect.scaled(toolkit.ratio()))));
        };
        self.0.host().happened.menu_picks.on(picked)
    }

    /// Runs the command `id` of what the editor placed, which it shows a menu of: a child's, or
    /// a tab's of its dock. `anchor`, in host coordinates, is the control pressed to run it, if one.
    pub fn run_action_of(&self, of: ActionOf, id: String, anchor: Option<Rect>) {
        self.0
            .host()
            .tell(ShellMessage::RunAction(ActionRun { of, id, anchor }));
        self.0.host().changed();
    }

    /// Runs `run` when what placed the dialog asks to dismiss it: while the subscription is held.
    /// While no callback is set, the host dismisses it itself.
    pub fn on_dismiss(&self, run: impl Fn(()) + 'static) -> Subscription {
        self.0.host().happened.dismissals.on(run)
    }

    pub fn leave_frame(&self) {
        self.0.host().tell(ShellMessage::LeaveFrame);
    }

    /// Asks the host to show the details of what the editor shows.
    pub fn show_details(&self) {
        self.0.host().tell(ShellMessage::Details);
        self.0.host().changed();
    }

    /// Whether the host draws the command palette (`open-block.host-palette`), so the frame
    /// keeps none of its own and asks for the host's with `open_palette`.
    pub fn host_palette(&self) -> bool {
        self.0.host().host_palette.get()
    }

    /// Every block the account's settings on this device are read from, with its type, as the
    /// editor opened (`be_block::root_settings::read_from`).
    pub fn settings_blocks(&self) -> Rc<[(Uuid, Uuid)]> {
        Rc::clone(&self.0.host().settings_blocks.borrow())
    }

    /// Drags something out of the editor, held by a pointer pressing one of its views: the host
    /// carries it over any editor from here on, and answers with `DragHeard::Ended`. None takes
    /// back what it dragged, which is gone.
    pub fn drag(&self, start: Option<DragStart>) {
        self.0.host().tell(ShellMessage::Drag(start));
    }

    /// What it heard of drags since this was last taken, in order: each comes with a frame.
    pub fn take_drags(&self) -> Vec<DragHeard> {
        std::mem::take(&mut self.0.host().drags_heard.borrow_mut())
    }

    /// Where the editor put what was dropped on it, in the points of the view it was dropped on,
    /// or that it did not take it (none). A drop it has not answered by the end of the frame it
    /// heard it in, it did not take.
    pub fn answer_drop(&self, put: Option<Rect>) {
        self.0.host().answer_drop(put);
    }

    /// Says whether the editor takes what is dragged over it where it is now, which the cursor
    /// shows.
    pub fn accept_drag(&self, accepted: bool) {
        self.0.host().say(|said| said.accepts_drag = accepted);
    }

    /// Starts a copy, which takes the place of every one started before it, in this app or
    /// another, and holds what `Copying::copied` hands it once that is rendered.
    pub fn copying(&self) -> Copying {
        let copy = self.0.host().copies.get() + 1;
        self.0.host().copies.set(copy);
        self.0.host().tell(ShellMessage::Copying(copy));
        Copying {
            host: self.0.host(),
            copy,
        }
    }

    /// Tells of each change of the docks: what hosts the editor's own, what the root changed in it
    /// or asks of it, and what the children declare in theirs.
    pub fn dock_changes(&self) -> Live<()> {
        Live::new(self.0.host().told(), Subject::Docks, || ())
    }
}
