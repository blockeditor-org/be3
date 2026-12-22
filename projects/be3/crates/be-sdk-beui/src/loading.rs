use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

/// How many things a view still waits for: each `LoadingPane` shown, and each child preview
/// whose picture has not come. The preview view provides one, so a picture of it is known to
/// show its content (`presented-frame.loading`), as a thumbnail must.
#[derive(Clone, Default)]
pub(crate) struct Loads(std::rc::Rc<std::cell::Cell<u32>>);

impl Loads {
    pub(crate) fn loading(&self) -> bool {
        self.0.get() > 0
    }

    /// Counts a wait while the calling scope lives, in the view that provides `Loads`, if any.
    pub(crate) fn hold() {
        if let Some(loads) = use_context::<Loads>() {
            loads.0.set(loads.0.get() + 1);
            on_cleanup(move || loads.0.set(loads.0.get().saturating_sub(1)));
        }
    }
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
pub fn LoadingPane(#[prop(default = "Loading".to_owned())] label: Prop<String>) -> NodeId {
    Loads::hold();
    view! {
        <LoadingState label @test_id={"editor.loading"} />
    }
}

#[component]
pub fn FailedPane(error: String) -> NodeId {
    view! {
        <Frame @test_id={"editor.failed"}>
            <EmptyState title={error} />
        </Frame>
    }
}

#[component]
pub fn Loaded(
    #[prop(default = "Loading".to_owned())] label: Prop<String>,
    #[prop(children)] content: Build<Child>,
) -> NodeId {
    let label = create_memo(move || label.get());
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

#[cfg(test)]
mod tests;
