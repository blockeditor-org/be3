//! When the session on its way to the window has its whole first picture (`crate::arrival`).

use super::Root;
use super::dock::RootDock;
use super::session::{Session, Showing, session_screen};

impl Root {
    /// Uncovers the session once it has its whole first picture, or was waited for long enough and
    /// drew something, as its apps answered the frame. Whether it is covered still. A host that
    /// draws nothing (`draws`) has no picture to wait for.
    pub(super) fn session_covered(&self, draws: bool) -> bool {
        let told = self.session_told();
        let session = self.session.borrow();
        let Some(Session {
            round,
            state: Showing::Running(hosted),
            children,
            ..
        }) = &*session
        else {
            return self.arrival.under_way();
        };
        if !self.arrival.covers(*round) {
            return false;
        }
        let whole = match draws {
            true => !told && !self.dock_changes() && children.arrived(hosted),
            false => hosted.app.started(),
        };
        let main = session_screen(hosted.editor);
        let drew = hosted.app.painted_size(main).is_some();
        if whole || self.arrival.gives_up(drew) {
            self.arrival.uncover(*round);
        }
        self.arrival.covers(*round)
    }

    /// Whether the root's dock draws something else in the next frame, as for a body that opened.
    fn dock_changes(&self) -> bool {
        let dock = self.dock.borrow();
        let next = dock.as_ref().and_then(RootDock::next);
        next.is_some_and(|next| next <= self.arrival.now.get())
    }
}
