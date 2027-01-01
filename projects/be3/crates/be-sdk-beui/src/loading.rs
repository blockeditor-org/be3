use beui::native::Document;
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, WindowId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_sdk::toolkit::Toolkit;
use be_sdk_api::ChildId;

use crate::{ChildState, Editor, LiveExt};

/// What a view still waits for (`presented-frame.loading`): each `LoadingPane` it shows, and in a
/// preview, whose picture must show its content, each child preview whose picture has not come. An
/// editor's preview provides one, and its frame one for all the views it is shown in, each of which
/// waits only for the panes in it: what loads in one tab's body says nothing of another's.
#[derive(Clone, Default)]
pub(crate) struct Loads {
    panes: Rc<RefCell<Vec<NodeId>>>,
    /// How much a preview's picture lacks.
    pictures: Option<Rc<Lacks>>,
}

#[derive(Default)]
struct Lacks {
    /// Still on its way.
    loading: Cell<u32>,
    /// For good.
    failed: Cell<u32>,
    /// All of it, as there is nothing to picture.
    empty: Cell<u32>,
}

impl Loads {
    pub(crate) fn of_preview() -> Self {
        Self {
            pictures: Some(Rc::default()),
            ..Self::default()
        }
    }

    pub(crate) fn loading(&self, document: &Document, window: WindowId) -> bool {
        let shows = |pane: &NodeId| {
            document.node_rect(*pane).is_some() && document.window_of(*pane) == window
        };
        (self.pictures.as_ref()).is_some_and(|lacks| lacks.loading.get() > 0)
            || self.panes.borrow().iter().any(shows)
    }

    /// Whether a preview lacks something for good (`presented-frame.failed`).
    pub(crate) fn failed(&self) -> bool {
        (self.pictures.as_ref()).is_some_and(|lacks| lacks.failed.get() > 0)
    }

    /// Whether a preview has nothing to picture (`presented-frame.empty`).
    pub(crate) fn empty(&self) -> bool {
        (self.pictures.as_ref()).is_some_and(|lacks| lacks.empty.get() > 0)
    }

    /// Counts `pane` while the calling scope lives, in the view that provides `Loads`, if any.
    fn hold(pane: NodeId) {
        if let Some(Self { panes, .. }) = use_context::<Self>() {
            panes.borrow_mut().push(pane);
            on_cleanup(move || panes.borrow_mut().retain(|held| *held != pane));
        }
    }
}

/// Leaves the preview it is called in waiting while `ready` says that what it shows is
/// `Pending::Loading`: a frame it draws until then is not kept as its block's thumbnail. One that
/// `Pending::Failed` shows as it is, but is not kept either. A block's content, a
/// blob's payload and a listing are waited for already (`EditorExt::content_signal`,
/// `ContentProjection::payload`, `LiveExt::signal`): this is for what is made from them later than the frame they arrive in.
pub fn hold_picture_until(ready: impl Fn() -> Ready<()> + 'static) {
    lacks_while(move || match ready() {
        Ok(()) => None,
        Err(Pending::Loading) => Some(|lacks| &lacks.loading),
        Err(Pending::Failed(_)) => Some(|lacks| &lacks.failed),
    });
}

/// Says of the preview it is called in, while `empty`, that it has nothing to picture: a text with no
/// words, a table with no rows. What places it shows the block's icon and name in its place, which a
/// picture of an empty page would leave blank.
pub fn no_picture_while(empty: impl Fn() -> bool + 'static) {
    lacks_while(move || empty().then_some(|lacks| &lacks.empty));
}

/// Counts what `lacks` says of the preview it is called in, if it is called in one.
fn lacks_while(lacks: impl Fn() -> Option<fn(&Lacks) -> &Cell<u32>> + 'static) {
    let Some(pictures) = use_context::<Loads>().and_then(|loads| loads.pictures) else {
        return;
    };
    create_binding(move || {
        let Some(which) = lacks() else {
            return;
        };
        let pictures = Rc::clone(&pictures);
        which(&pictures).update(|held| held + 1);
        on_cleanup(move || which(&pictures).update(|held| held.saturating_sub(1)));
    });
}

/// What the host answered `asked`, as an async memo reads it: a failure is `Failed`, and a
/// question the host dropped (it closed) is still loading.
pub async fn answer<T>(asked: be_sdk::Asked<Result<T, be_sdk::Failure>>) -> Ready<T> {
    match asked.await {
        Some(Ok(answer)) => Ok(answer),
        Some(Err(failure)) => Err(Pending::Failed(failure.to_string())),
        None => Err(Pending::Loading),
    }
}

/// A `LoadingState` that a preview of the view waits for.
#[component]
pub fn LoadingPane(label: Prop<String>) -> NodeId {
    let pane = view! {
        <LoadingState label @test_id={"editor.loading"} />
    };
    Loads::hold(pane);
    pane
}

/// The editor a `FailedPane` in its view tries again for.
#[derive(Clone, Copy)]
pub(crate) struct Failing(pub(crate) Editor);

/// Why something cannot be shown, with a button to try again while a listing the editor reads
/// failed: content that does not open says itself what may be done about it. A preview with one
/// is not kept as its block's thumbnail.
#[component]
pub fn FailedPane(error: String) -> NodeId {
    let failed = error.clone();
    hold_picture_until(move || Err(Pending::Failed(failed.clone())));
    let editor = use_context::<Failing>().map(|Failing(editor)| editor);
    let failing = editor.map(|editor| editor.failing().signal());
    let again = move || {
        if let Some(editor) = editor {
            editor.try_again();
        }
    };
    let title = store(error);
    view! {
        <Frame @test_id={"editor.failed"}>
            <Show
                value={move || failing.is_some_and(|failing| failing.get())}
                fallback={move || view! {
                    <EmptyState title={title.with(Clone::clone)} />
                }}
            >
                <EmptyState
                    title={title.with(Clone::clone)}
                    action={view! {
                        <Button label="Try again" @test_id={"editor.try-again"} on_click={again} />
                    }}
                />
            </Show>
        </Frame>
    }
}

/// Why `editor`'s child whose `state` this is shows nothing (`ChildState::error`), with a button
/// to try it again where the host waits for that (`ChildState::reopens`).
#[component]
pub fn FailedChild(editor: Editor, state: ReadSignal<ChildState>) -> NodeId {
    let error = create_memo(move || state.with(|state| state.error.clone().unwrap_or_default()));
    let reopens = create_memo(move || state.with(|state| state.child.filter(|_| state.reopens)));
    view! {
        <Show
            value={reopens}
            fallback={move || view! {
                <EmptyState title={error} />
            }}
        >|child: ReadSignal<ChildId>|
            <EmptyState
                title={error}
                action={view! {
                    <Button
                        label="Try again"
                        @test_id={"editor.child.reopen"}
                        on_click={move || Toolkit::of(editor).reopen_child(child.get_untracked())}
                    />
                }}
            />
        </Show>
    }
}

#[component]
pub fn Loaded(
    #[prop(default = "Loading".to_owned())] label: Prop<String>,
    #[prop(children)] content: Build<Child>,
) -> NodeId {
    let label = label.memo();
    let fallback = move |pending: Pending| match pending {
        Pending::Loading => view! {
            <LoadingPane label={label} />
        },
        Pending::Failed(error) => view! {
            <FailedPane error />
        },
    };
    view! {
        <Loading fallback>|| { content.call() }</Loading>
    }
}
