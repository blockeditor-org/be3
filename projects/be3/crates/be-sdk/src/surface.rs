use std::rc::Rc;

use be_lib_geometry::{Rect, Rotation, Vec2};
use be_sdk_api::shell_types::{
    ActionOf, ActionRun, CopiedItems, DragOver, DragStart, ShellMessage,
};
use be_sdk_api::{ChildContent, ChildId, ChildPlacement, ClipItem, View, ViewId, ViewState};
use uuid::Uuid;

use crate::live::Subject;
use crate::{EditorHost, Live, Subscription};

/// What the editor hears of drags (`Surface::take_drags`).
#[derive(Clone, Debug, PartialEq)]
pub enum DragHeard {
    /// Something is dragged over one of its views, or dropped there, which it answers with
    /// `answer_drop` in that frame, if it takes it; none once it left.
    Over(Option<DragOver>),
    /// What it dragged out of itself (`Surface::drag`) is carried no more: another editor
    /// took it, or it was put down.
    Ended { taken: bool },
}

/// A copy an editor started (`Surface::copying`).
pub struct Copying {
    host: EditorHost,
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

/// What draws an editor tells the host of its frame, and hears for it: be-sdk-beui does. An
/// app that draws itself lacks some of it here: the state of a placed child, what covers the
/// children, what the frame measured and its scale are `EditorCore`'s until
/// projects/be3/plans/one_editor.md is done.
#[derive(Clone)]
pub struct Surface(pub(crate) EditorHost);

impl Surface {
    pub fn of(host: EditorHost) -> Self {
        Self(host)
    }

    pub fn in_view<R>(&self, view: View, within: impl FnOnce() -> R) -> R {
        let held = self.0.showing.replace(Some(view));
        let done = within();
        self.0.showing.set(held);
        done
    }

    /// Places a child in the view drawn now, on those placed before it, and says which it is:
    /// `placed.child` is not read. `dock_tab` is the editor's own dock tab it is in the body of,
    /// by which it stays the same child whichever view shows that tab.
    pub fn place_child(&self, mut placed: ChildPlacement, dock_tab: Option<u64>) -> ChildId {
        let view = self.0.shown_view().unwrap_or(ViewId::MAIN);
        let rotation = Rotation::new(placed.rect.center(), placed.rotation);
        placed.clip = placed.clip.intersect(rotation.bounds(placed.rect));
        placed.corner_radius = placed.corner_radius.max(0.0);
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
        self.0.children.borrow_mut().place(view, dock_tab, placed)
    }

    /// The person asked to try this child again, whose app stopped on it too often
    /// (`ChildState::reopens`).
    pub fn reopen_child(&self, child: ChildId) {
        self.0.tell(ShellMessage::ReopenChild(child));
        self.0.changed();
    }

    /// The menu of the editor's view `view`, with the actions it names, whether or not the view
    /// describes them too (`Frame::actions`).
    pub fn set_menu(&self, view: ViewId, menu: ViewState) {
        let mut menus = self.0.menus.borrow_mut();
        let held = menus.get(&view);
        if held.map_or(menu.menu.is_empty(), |held| *held == menu) {
            return;
        }
        match menu.menu.is_empty() {
            true => menus.remove(&view),
            false => menus.insert(view, menu),
        };
        drop(menus);
        self.0.menus_changed.set(true);
        self.0.changed();
    }

    /// Runs `run` with the view whose menu the person picked from, and the id of what they picked.
    pub fn on_menu_pick(&self, run: impl Fn((ViewId, String)) + 'static) -> Subscription {
        self.0.happened.menu_picks.on(run)
    }

    /// Runs the command `id` of what the editor placed, which it shows a menu of: a child's, or
    /// a tab's of its dock.
    pub fn run_action_of(&self, of: ActionOf, id: String) {
        // The session says where that is (`EditorSession::outbound`).
        self.0.tell(ShellMessage::RunAction(ActionRun {
            of,
            id,
            anchor: None,
        }));
        self.0.changed();
    }

    /// Runs `run` when what placed the dialog asks to dismiss it: while the subscription is held.
    /// While no callback is set, the host dismisses it itself.
    pub fn on_dismiss(&self, run: impl Fn(()) + 'static) -> Subscription {
        self.0.happened.dismissals.on(run)
    }

    pub fn leave_frame(&self) {
        self.0.tell(ShellMessage::LeaveFrame);
    }

    /// Asks the host to show the details of what the editor shows.
    pub fn show_details(&self) {
        self.0.tell(ShellMessage::Details);
        self.0.changed();
    }

    /// Whether the host draws the command palette (`open-block.host-palette`), so the frame
    /// keeps none of its own and asks for the host's with `open_palette`.
    pub fn host_palette(&self) -> bool {
        self.0.host_palette.get()
    }

    /// Every block the account's settings on this device are read from, with its type, as the
    /// editor opened (`be_block::root_settings::read_from`).
    pub fn settings_blocks(&self) -> Rc<[(Uuid, Uuid)]> {
        Rc::clone(&self.0.settings_blocks.borrow())
    }

    /// Drags something out of the editor, held by a pointer pressing one of its views: the host
    /// carries it over any editor from here on, and answers with `DragHeard::Ended`. None takes
    /// back what it dragged, which is gone.
    pub fn drag(&self, start: Option<DragStart>) {
        self.0.tell(ShellMessage::Drag(start));
    }

    /// What it heard of drags since this was last taken, in order: each comes with a frame.
    pub fn take_drags(&self) -> Vec<DragHeard> {
        std::mem::take(&mut self.0.drags_heard.borrow_mut())
    }

    /// Where the editor put what was dropped on it, in the points of the view it was dropped on,
    /// or that it did not take it (none). A drop it has not answered by the end of the frame it
    /// heard it in, it did not take.
    pub fn answer_drop(&self, put: Option<Rect>) {
        self.0.drop_owed.set(false);
        self.0.tell(ShellMessage::Dropped(put));
    }

    /// Says whether the editor takes what is dragged over it where it is now, which the cursor
    /// shows.
    pub fn accept_drag(&self, accepted: bool) {
        self.0.say(|said| said.accepts_drag = accepted);
    }

    /// Starts a copy, which takes the place of every one started before it, in this app or
    /// another, and holds what `Copying::copied` hands it once that is rendered.
    pub fn copying(&self) -> Copying {
        let copy = self.0.copies.get() + 1;
        self.0.copies.set(copy);
        self.0.tell(ShellMessage::Copying(copy));
        Copying {
            host: self.0.clone(),
            copy,
        }
    }

    /// Tells of each change of the docks: what hosts the editor's own, what the root changed in it
    /// or asks of it, and what the children declare in theirs.
    pub fn dock_changes(&self) -> Live<()> {
        Live::new(self.0.told(), Subject::Docks, || ())
    }
}
