//! One run of an app as its host keeps it: what the host told the app and heard from it since
//! its module started (projects/be3/guides/apps/runtime.md, When an app stops). A host keeps one
//! `Run` per app and drives its pieces; an app that stops starts again as a new run.
use be_sdk_api::{
    AppInput, EditorInstanceId, Fonts, ScreenId, ScreenLayout, ScreenPlacement, ScreenRequest,
    Surroundings,
};

use crate::{
    calls::AppCall,
    holds::{Holds, Shown},
    pacing::Pacing,
    session::Session,
};

/// An app's run, with `A` the answers the host holds for a later poll (`Holds`).
pub struct Run<A> {
    pub session: Session,
    /// What the host has to send the app once its session runs.
    queued: Vec<AppCall>,
    /// The editors that opened before the app said hello, which it is told of before anything
    /// queued.
    opening: Vec<EditorInstanceId>,
    pub holds: Holds<A>,
    pub shown: Shown,
    pub pacing: Pacing,
    /// The frames asked of the app as it was last sent something it answers with one
    /// (`send_for_frame`), once it was.
    sent_at: Option<u64>,
    /// The screens last sent (`AppCall::Screens`).
    pub screens: Vec<ScreenRequest>,
    /// The app's screens as the host lays them out: its last layout, with the anchored views it
    /// closed kept until the present that closed them is taken in (`place`, `lay_out`).
    layout: ScreenLayout,
    told: Told,
}

/// What the host told the run that it tells every run: each is sent again only when it changes.
struct Told {
    fonts: bool,
    surroundings: Surroundings,
}

/// What the host tells its apps as it stands now, for `Run::tell`.
pub struct Telling<F> {
    /// The fonts the host bundles, made only when the run has yet to hear them.
    pub fonts: F,
    pub surroundings: Surroundings,
}

impl<A> Run<A> {
    /// A first run, told `surroundings` with its hello (`Run::surroundings`).
    pub fn new(session: Session, surroundings: Surroundings) -> Self {
        Self {
            session,
            queued: Vec::new(),
            opening: Vec::new(),
            holds: Holds::default(),
            shown: Shown::default(),
            pacing: Pacing::default(),
            sent_at: None,
            screens: Vec::new(),
            layout: ScreenLayout::default(),
            told: Told {
                fonts: false,
                surroundings,
            },
        }
    }

    /// The app's screens as the host lays them out.
    pub fn layout(&self) -> &ScreenLayout {
        &self.layout
    }

    /// Takes the app's new screens: answers what to lay out now (`lay_out`). An anchored view
    /// (`anchored`) they leave out stays, showing its last frame, until the frame that closed it
    /// is drawn (`Shown::place`).
    pub fn place(
        &mut self,
        layout: ScreenLayout,
        anchored: impl Fn(ScreenId) -> bool,
    ) -> ScreenLayout {
        self.shown.place(&self.layout, layout, anchored)
    }

    /// Lays the app's screens out as `layout`, keeping the last frame of each view it leaves out
    /// that the host still holds, as `keep` answers it (`Shown::keep_left_out`).
    pub fn lay_out(
        &mut self,
        layout: ScreenLayout,
        keep: impl Fn(&ScreenPlacement) -> Option<ScreenPlacement>,
    ) {
        self.shown.keep_left_out(&self.layout, &layout, keep);
        self.layout = layout;
    }

    /// The placement a screen is drawn from: its kept last frame while it has one, else the
    /// layout's.
    pub fn placement(&self, screen: ScreenId) -> Option<&ScreenPlacement> {
        self.shown.placement(&self.layout, screen)
    }

    /// The surfaces the layout and the kept frames hold.
    pub fn retained_surfaces(&self) -> Vec<u32> {
        self.shown.retained_surfaces(&self.layout)
    }

    /// Sends the app `messages` it answers with a frame (input, an action, a change it shows):
    /// asks it for one if there are any (`Pacing::need_if`). Answers what to send now
    /// (`queue`).
    pub fn send_for_frame(&mut self, messages: Vec<AppCall>) -> Vec<AppCall> {
        if !messages.is_empty() {
            self.pacing.need();
            self.sent_at = Some(self.pacing.answered().0);
        }
        self.queue(messages)
    }

    /// What it was last sent for a frame (`send_for_frame`), once it was, for `took_in`.
    pub fn last_sent(&self) -> Option<u64> {
        self.sent_at
    }

    /// Whether the app drew a frame that took in what it was sent up to `sent` (`last_sent`): what
    /// a key pressed before changed is with whatever serves its editors by then.
    pub fn took_in(&self, sent: Option<u64>) -> bool {
        sent.is_none_or(|sent| self.pacing.answered().1 > sent)
    }

    /// Queues `messages` for the app, asking it for a frame if any comes with one
    /// (`AppCall::comes_with_frame`). Answers what to send now: everything queued, once its
    /// session runs (`deliverable`).
    pub fn queue(&mut self, messages: impl IntoIterator<Item = AppCall>) -> Vec<AppCall> {
        let before = self.queued.len();
        self.queued.extend(messages);
        // What comes with a frame asks for one however it is sent (`AppCall::comes_with_frame`),
        // so the app, which asks none of its own for it, is drawn after it.
        self.pacing
            .need_if(self.queued[before..].iter().any(AppCall::comes_with_frame));
        self.deliverable()
    }

    /// What is queued, taken once the session runs: until then it waits.
    pub fn deliverable(&mut self) -> Vec<AppCall> {
        match self.session.running() {
            true => std::mem::take(&mut self.queued),
            false => Vec::new(),
        }
    }

    /// Has the app told of the editor `editor` once it says hello (`take_opening`).
    pub fn open_once_started(&mut self, editor: EditorInstanceId) {
        self.opening.push(editor);
    }

    /// The editors to tell the app of as it says hello, before what is queued (`deliverable`),
    /// which may ask for their screens.
    pub fn take_opening(&mut self) -> Vec<EditorInstanceId> {
        std::mem::take(&mut self.opening)
    }

    /// Closes the editor `editor` if the app has yet to be told of it, and answers whether it
    /// did. The app is then never told of it, nor sent what was queued for it: an app stops at
    /// the screen of an editor it does not have.
    pub fn close_unopened(&mut self, editor: EditorInstanceId) -> bool {
        let Some(at) = self.opening.iter().position(|opening| *opening == editor) else {
            return false;
        };
        self.opening.remove(at);
        let mut screens = Vec::new();
        self.queued.retain_mut(|call| {
            if let AppCall::Screens(asked) = call {
                asked.retain(|request| {
                    let forgotten = request.instance == editor;
                    if forgotten {
                        screens.push(request.screen);
                    }
                    !forgotten
                });
            }
            // No wildcard: a call added to the protocol says here whether it is an editor's.
            match call {
                AppCall::Input(AppInput::Batch(batch)) => !screens.contains(&batch.screen),
                AppCall::Input(AppInput::NodeAction { screen, .. }) => !screens.contains(screen),
                AppCall::Input(AppInput::RunAction { view, .. }) => view.instance != editor,
                AppCall::Surface(instance, _) => *instance != editor,
                AppCall::Screens(_)
                | AppCall::Surroundings(_)
                | AppCall::Fonts(_)
                | AppCall::Configure(_)
                | AppCall::Draw { .. }
                | AppCall::BlockTypes(_)
                | AppCall::DebugTemplates(_)
                | AppCall::PutAway
                | AppCall::Paintings => true,
            }
        });
        true
    }

    /// The surroundings the app was last told, which the host's answer to its hello carries.
    pub fn surroundings(&self) -> Surroundings {
        self.told.surroundings
    }

    /// What of `telling` the app has yet to be told: the fonts once its session runs, and the
    /// surroundings whenever they change from those a starting app is told with its hello.
    pub fn tell(&mut self, telling: Telling<impl FnOnce() -> Fonts>) -> Vec<AppCall> {
        let told = &mut self.told;
        let mut calls = Vec::new();
        if self.session.running() && !told.fonts {
            told.fonts = true;
            calls.push(AppCall::Fonts((telling.fonts)()));
        }
        if told.surroundings != telling.surroundings {
            told.surroundings = telling.surroundings;
            calls.push(AppCall::Surroundings(telling.surroundings));
        }
        calls
    }
}

#[cfg(test)]
mod tests;
