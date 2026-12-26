use super::*;
use crate::reactive::KeepAlive;

#[component]
fn Counted(builds: Signal<u32>, runs: Signal<u32>, tick: Signal<u32>) -> DomNode {
    builds.update(|builds| *builds += 1);
    create_effect(move || {
        tick.get();
        runs.update(|runs| *runs += 1);
    });
    view! {
        <Element tag="p" text="kept" />
    }
}

#[test]
fn a_mock_dom_kept_subtree_is_built_once_paused_while_hidden_and_moves_between_parents() {
    let _root = ::beui_reactive::RootScope::new();
    fresh_ids();
    let scope = Scope::new();
    let (builds, runs) = (create_signal(0_u32), create_signal(0_u32));
    let tick = create_signal(0_u32);
    let left = create_signal(true);
    let shown = create_signal(true);
    let right = create_memo(move || shown.get() && !left.get());
    let on_left = create_memo(move || shown.get() && left.get());
    let page = scope.run(|| {
        view! {
            <KeepAlive>
                <Element tag="div">
                    <Show value={on_left}>
                        <Kept key="panel">||
                            <Counted builds={builds} runs={runs} tick={tick} />
                        </Kept>
                    </Show>
                    <Show value={right}>
                        <Kept key="panel">||
                            <Counted builds={builds} runs={runs} tick={tick} />
                        </Kept>
                    </Show>
                </Element>
            </KeepAlive>
        }
    });
    let html = page.html();
    assert!(
        html.contains("<portal id=") && html.contains(">kept</p></portal>"),
        "{html}"
    );
    let p_id = html
        .split("<p id=")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .map(str::to_owned);
    assert_eq!((builds.get_untracked(), runs.get_untracked()), (1, 1));

    shown.set(false);
    flush();
    assert!(
        !page.html().contains("<p id="),
        "hidden, it is shown nowhere: {}",
        page.html()
    );
    tick.set(1);
    flush();
    assert_eq!(
        runs.get_untracked(),
        1,
        "nothing in a hidden kept subtree runs"
    );

    left.set(false);
    shown.set(true);
    flush();
    let html = page.html();
    let moved_id = html
        .split("<p id=")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .map(str::to_owned);
    assert_eq!(
        builds.get_untracked(),
        1,
        "shown again elsewhere, it is not built again: {html}"
    );
    assert_eq!(
        moved_id, p_id,
        "the same node shows in the other place: {html}"
    );
    assert_eq!(html.matches("<p id=").count(), 1, "{html}");
    assert_eq!(
        runs.get_untracked(),
        2,
        "resumed, it catches up once on what changed while it was paused"
    );
    drop(scope);
}
