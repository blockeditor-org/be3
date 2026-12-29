use super::*;

#[test]
fn overlays_take_no_spacing_in_a_list() {
    painting([120, 100], || {
        let closed = || {
            view! {
                <Overlay anchor={OverlayAnchor::Point(Pos2::ZERO)} open={false}>
                    <Frame width={10.0} height={10.0} fill={AMBER} />
                </Overlay>
            }
        };
        view! {
            <Root clear_color={PAPER}>
                <List spacing={20.0}>
                    {swatch(BLUE, 120.0, 30.0)}
                    {closed()}
                    <Overlays>
                        {closed()}
                        {closed()}
                    </Overlays>
                    {swatch(GREEN, 120.0, 30.0)}
                </List>
            </Root>
        }
    })
    .snapshot("html_overlays_in_a_list.browser");
}
