use super::*;
use crate::ThemeKind;
use crate::reactive::view;

/// A page says each colour for both schemes, and the browser chooses. No host draws glass there, so
/// nothing is written for glass either, whose colours are of one scheme.
#[test]
fn what_is_written_on_a_panel_follows_the_scheme_on_the_html_core() {
    for kind in [ThemeKind::Light, ThemeKind::Dark] {
        crate::html::choose_theme(Some(kind));
        flush();
        let markup = crate::html::render_to_string(|| {
            view! {
                <Root>
                    <List spacing=Space::None>
                        <Dialog
                            open=true
                            title="Delete the block?"
                            actions={vec![DialogAction::primary("Delete", || {}), DialogAction::cancel("Cancel")]}
                        >
                            <Text>"Its history goes with it."</Text>
                        </Dialog>
                        <ModalSheet open=true on_dismiss={|| ()}>
                            <Text color=TextColor::Muted>"On a sheet"</Text>
                        </ModalSheet>
                    </List>
                </Root>
            }
        });
        for said in ["Delete the block?", "Its history", "Cancel", "On a sheet"] {
            assert!(markup.contains(said), "{said} in {markup}");
        }
        let colors: Vec<&str> = (markup.split([';', '"']))
            .filter_map(|declared| declared.trim().strip_prefix("color:"))
            .map(str::trim)
            .collect();
        assert!(!colors.is_empty(), "{markup}");
        let fixed: Vec<_> = (colors.iter())
            .filter(|color| !color.starts_with("var("))
            .collect();
        assert!(fixed.is_empty(), "{kind:?}: {fixed:?}");
    }
    crate::html::choose_theme(None);
    flush();
}
