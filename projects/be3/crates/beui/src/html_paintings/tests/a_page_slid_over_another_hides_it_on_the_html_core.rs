use super::*;
use crate::reactive::view;
use crate::unstyled::BackSlideApi;

#[test]
fn a_page_slid_over_another_hides_it_on_the_html_core() {
    painting([320, 160], || {
        let slide = ComponentRef::<BackSlideApi>::new();
        let page = view! {
            <Root>
                <BackSlide
                    api=slide
                    behind={|| view! {
                        <Text>"The page beneath, which is not to be seen"</Text>
                    }}
                >
                    <Frame padding=Space::Xl2>
                        <Text>"The page over it"</Text>
                    </Frame>
                </BackSlide>
            </Root>
        };
        slide.get().arrive();
        page
    })
    .snapshot("html_page_slid_over_another.browser");
}
