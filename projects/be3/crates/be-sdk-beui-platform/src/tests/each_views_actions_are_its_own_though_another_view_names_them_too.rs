use super::*;

/// Two canvases of one app each have an Undo, and one can undo while the other cannot.
#[test]
fn each_views_actions_are_its_own_though_another_view_names_them_too() {
    let _root = RootScope::new();
    let second = EditorInstanceId(2);
    let mut surface = launched(
        &EditorHost::default(),
        Windowed::new(move |id| {
            styled::Action::new("undo", "Undo", || {})
                .enabled(move || id.instance != second)
                .register();
            view! {
                <styled::Frame />
            }
        }),
    );
    let first = whole(40.0, 30.0);
    let mut other = whole(20.0, 10.0);
    other.instance = second;
    let mut said = [Vec::new(), Vec::new()];
    for _ in 0..3 {
        let frames = surface.frame(&[first.clone(), other.clone()]);
        for (said, frame) in said.iter_mut().zip(frames) {
            if let Some(actions) = frame.actions {
                *said = actions
                    .into_iter()
                    .map(|action| (action.id, action.enabled))
                    .collect();
            }
        }
    }
    let named = |id: &str, enabled| (id.to_owned(), enabled);
    assert_eq!(said[0], [named("undo", true)], "the first view's");
    assert_eq!(said[1], [named("undo", false)], "the second view's");
}
