use super::*;
use crate::datetime::{Date, DateTime, Time};

#[test]
fn what_is_written_in_a_field_that_cannot_be_used_is_muted_on_e_paper_alone() {
    for theme in [Theme::EPAPER, Theme::DARK, Theme::LIGHT] {
        let _root = RootScope::new();
        let noon = DateTime::new(Date::new(2026, 3, 4), Time::new(12, 30));
        let document = build_node(move || {
            view! {
                <ThemeProvider theme={theme}>
                    <unstyled::Container>||
                        <styled::List spacing=styled::Space::Lg>
                            <styled::TextInput
                                @test_id="text"
                                value={"Ada".to_owned()}
                                disabled=true
                            />
                            <styled::Select
                                @test_id="select"
                                options={view! {
                                    <unstyled::ChoiceItem value="One" label="One" />
                                }}
                                selected={Some("One")}
                                disabled=true
                            />
                            <styled::DateTimePicker
                                @test_id="date"
                                value={Some(noon)}
                                disabled=true
                            />
                        </styled::List>
                    </unstyled::Container>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, SIZE);
        harness.settle();
        let output = harness.frame(Vec::new());
        let shapes = output.main().shapes();
        let wanted = match theme.kind {
            ThemeKind::EPaper => theme.text_muted,
            _ => theme.text,
        };
        for id in ["text", "select", "date"] {
            let field = harness.rect(harness.find(id));
            let written = shapes.iter().find_map(|shape| match shape {
                Shape::Text { origin, color, .. } if field.contains(*origin) => Some(*color),
                _ => None,
            });
            assert_eq!(written, Some(wanted), "{id}, {:?}", theme.kind);
        }
    }
}
