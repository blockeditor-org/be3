use beui_components_unstyled as unstyled;
use beui_view::primitives::Layers;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::frame::{ColorRole, Frame};
use crate::theme::use_theme;
use crate::tokens::Movement;

/// `unstyled::BackSlide` moving on the theme's movements, with the page `behind`
/// dimmed as far as the moving one covers it. The moving page is opaque, out to the edges of what
/// shows it, for as long as it moves: at rest it lies on what is there anyway.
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
    let moves = create_signal(false);
    let fill = create_memo(move || match moves.get() {
        true => ColorRole::Background,
        false => ColorRole::None,
    });
    view! {
        <unstyled::BackSlide
            enabled
            api
            on_back={on_back}
            on_slide={move |moving: Option<unstyled::PageMove>| {
                if moves.get_untracked() != moving.is_some() {
                    moves.set(moving.is_some());
                }
            }}
            behind={move |cover: ReadSignal<f32>| {
                let shade = create_memo(move || {
                    let shade = ColorRole::ScrimSoft.resolve(&theme);
                    ColorRole::Custom(shade.scale_alpha(cover.get()))
                });
                view! {
                    <Layers>
                        {behind.call()}
                        <Frame fill={shade} fill_insets=true />
                    </Layers>
                }
            }}
        >
            <Frame fill={fill} fill_insets=true>{children}</Frame>
        </unstyled::BackSlide>
    }
}
