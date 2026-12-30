use super::*;

#[test]
fn format_views_keeps_comments_where_they_stand() {
    let kept = r#"fn build() -> NodeId {
    view! {
        // Above the root.
        <Stack spacing=8.0> // Beside its tag.
            // Above a child,
            // over two lines.
            <Row key /> // Beside a child.
            /* A block. */
            <Text
                // Above a value.
                value={label}
                size=12.0 // Beside a value.
                // Below them.
            />
            <Button
                @click={
                    // First in an expression.
                    close(id)
                }
                label={
                    name // Last in one.
                }
            />
            <Dynamic value={state.page}>|opened: Opened| {
                // First in a block.
                let api = state.slide;
                view! {
                    // First in a view of its own.
                    <Page opened api />
                }
                // Last in a block.
            }</Dynamic>
            <Show value={open}>||
                // First under a head.
                <Page />
            </Show>
            <Show value={open}>|| {
                // Beside a view that is all of the block.
                view! {
                    <Page />
                }
            }</Show>
            <>
                // Alone.
            </>
            // Below the last child.
        </Stack>
        // Below the root.
    }
}
"#;
    let source = r#"fn build() -> NodeId {
    view! {
        // Above the root.
        <Stack spacing=8.0> // Beside its tag.
     // Above a child,
            // over two lines.
            <Row   key /> // Beside a child.
            /* A block. */
            <Text
                // Above a value.
                value={label}
                size = 12.0 // Beside a value.
                // Below them.
            />
            <Button
                @click = {
                    // First in an expression.
                    close(id)
                }
                label={
                    name // Last in one.
                }
            />
            <Dynamic value={state.page}>|opened: Opened| {
                // First in a block.
                let api = state.slide;
                view! {
                    // First in a view of its own.
                    <Page   opened api/>
                }
                // Last in a block.
            }</Dynamic>
            <Show value={open}>||
                // First under a head.
                <Page />
            </Show>
            <Show value={open}>|| {
                // Beside a view that is all of the block.
                view! {
                    <Page />
                }
            }</Show>
            <>
                // Alone.
            </>
            // Below the last child.
        </Stack>
        // Below the root.
    }
}
"#;

    assert_eq!(formatted(kept), kept);
    assert_eq!(formatted(source), kept);
}
