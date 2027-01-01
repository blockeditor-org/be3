use super::*;

#[test]
fn a_field_that_cannot_be_used_is_drawn_fainter() {
    let _root = RootScope::new();
    let disabled = create_signal(false);
    let document = build_node(move || {
        view! {
            <ThemeProvider theme={Theme::DARK}>
                <unstyled::Container>||
                    <styled::List spacing=styled::Space::Lg>
                        <styled::TextInput
                            @test_id="text"
                            value={"Ada".to_owned()}
                            disabled={disabled}
                        />
                        <styled::Select
                            @test_id="select"
                            options={view! {
                                <unstyled::ChoiceItem value="One" label="One" />
                            }}
                            selected={Some("One")}
                            disabled={disabled}
                        />
                        <styled::DateTimePicker @test_id="date" disabled={disabled} />
                    </styled::List>
                </unstyled::Container>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::sized(document, SIZE);
    for off in [false, true, false] {
        disabled.set(off);
        harness.settle();
        for id in ["text", "select", "date"] {
            let field = harness.find(id);
            let document = harness.document();
            let mut pending = vec![field];
            let mut faint = false;
            while let Some(node) = pending.pop() {
                let frame = document.arena.kind_of::<FrameNode>(node);
                faint |= frame.is_some_and(|frame| document.arena.get_as(frame).opacity < 1.0);
                pending.extend(document.children(node));
            }
            assert_eq!(faint, off, "{id}");
        }
    }
}
