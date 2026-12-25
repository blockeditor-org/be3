use super::*;
use crate::reactive::view;
use crate::{primitives, unstyled};

#[test]
fn a_long_modal_sheet_on_the_html_core() {
    painting([480, 320], || {
        view! {
            <Root>
                <unstyled::Modal open=true on_dismiss={|| {}}>||
                    <primitives::Backdrop
                        color={crate::Color32::from_rgba_unmultiplied(0, 0, 0, 96)}
                    >
                        <List spacing=Space::None>
                            <primitives::Spacer />
                            <ListItem shrink=1.0>
                                <Frame fill=ColorRole::Surface height=Size::Custom(200.0)>
                                    <Scroll>
                                        <List spacing=Space::None>
                                            <ForEach
                                                value={(1..=30).collect::<Vec<usize>>()}
                                            >|row: usize|
                                                <ActionRow
                                                    label={format!("Row {row}")}
                                                    on_click={|| {}}
                                                />
                                            </ForEach>
                                        </List>
                                    </Scroll>
                                </Frame>
                            </ListItem>
                        </List>
                    </primitives::Backdrop>
                </unstyled::Modal>
            </Root>
        }
    })
    .snapshot("html_long_modal_sheet.browser");
}
