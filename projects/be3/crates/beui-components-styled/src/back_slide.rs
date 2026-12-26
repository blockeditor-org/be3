use beui_components_unstyled as unstyled;
use beui_view::primitives::Layers;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::frame::{ColorRole, Frame};
use crate::theme::use_theme;
use crate::tokens::Movement;

/// `unstyled::BackSlide` moving on the theme's movements, with the page `behind`
/// dimmed as far as the moving one covers it.
#[component]
pub fn BackSlide(
    #[prop(default = true)] enabled: Prop<bool>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::BackSlideApi>,
    #[prop(default = Callback::default())] on_back: Callback<()>,
    behind: Option<BuildFn<NodeId>>,
    children: Child,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    let theme = use_theme();
    let Some(behind) = behind else {
        return view! {
            <unstyled::BackSlide enabled api on_back={on_back}>{children}</unstyled::BackSlide>
        };
    };
    view! {
        <unstyled::BackSlide
            enabled
            api
            on_back={on_back}
            behind={move |cover: ReadSignal<f32>| {
                let shade = create_memo(move || {
                    let shade = ColorRole::ScrimSoft.resolve(&theme);
                    ColorRole::Custom(shade.scale_alpha(cover.get()))
                });
                view! {
                    <Layers>
                        {behind.call()}
                        <Frame fill={shade} />
                    </Layers>
                }
            }}
        >
            {children}
        </unstyled::BackSlide>
    }
}
