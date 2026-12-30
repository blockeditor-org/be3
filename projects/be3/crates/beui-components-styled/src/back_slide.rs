use be_lib_glass_look::ONLY;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::Beside;
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{AboveEmbeds, Align, Align2, InsetSides};

use crate::frame::{ColorRole, Frame};
use crate::material::{PanelCover, page_edge, within_panel};
use crate::text::provide_on_glass;
use crate::theme::use_theme;
use crate::tokens::{Movement, Stroke};

/// What the content of a surface lies on, where that is not the window's background: said by what
/// draws the surface.
#[derive(Clone, Copy)]
pub enum Ground {
    Filled(ColorRole),
    /// A `Material::Panel`, as in a sheet, whose glass a page over another shows as it does.
    Panel,
}

impl Ground {
    /// Says so of what the component holds, and to its text.
    pub fn provide(self) {
        provide_context(self);
        provide_on_glass(move || matches!(self, Ground::Panel));
    }

    pub(crate) fn here() -> Self {
        use_context::<Ground>().unwrap_or(Ground::Filled(ColorRole::Background))
    }
}

/// `unstyled::BackSlide` moving on the theme's movements, with the page `behind` dimmed as far as
/// the moving one covers it, and its edge drawn as `PageEdge` has it.
/// The moving page is opaque, out to the edges of what shows it, for as long as it moves: at rest
/// it lies on what is there anyway.
#[component]
pub fn BackSlide(
    #[prop(default = true)] enabled: Prop<bool>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::BackSlideApi>,
    #[prop(default = Callback::default())] on_back: Callback<()>,
    /// As on `unstyled::BackSlide`.
    #[prop(default = Callback::default())]
    on_slide: Callback<Option<unstyled::PageMove>>,
    behind: Option<BuildFn<NodeId>>,
    children: Child,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    let theme = use_theme();
    let Some(behind) = behind else {
        return view! {
            <unstyled::BackSlide enabled api on_back={on_back} on_slide={on_slide}>
                {children}
            </unstyled::BackSlide>
        };
    };
    let moves = create_signal(false);
    // On a panel its edge would be a second glass over the panel's.
    let edged = !within_panel();
    let page = match Ground::here() {
        Ground::Panel => view! {
            <PanelCover solid={moves}>{children}</PanelCover>
        },
        Ground::Filled(ground) => {
            let fill = create_memo(move || match moves.get() {
                true => ground,
                false => ColorRole::None,
            });
            view! {
                <Frame fill={fill} fill_insets=true>{children}</Frame>
            }
        }
    };
    view! {
        <unstyled::BackSlide
            enabled
            api
            on_back={on_back}
            on_slide={move |moving: Option<unstyled::PageMove>| {
                on_slide.call(moving);
                if moves.get_untracked() != moving.is_some() {
                    moves.set(moving.is_some());
                }
            }}
            edge={move |beside: Beside| view! {
                <PageEdge beside glass={edged} />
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
            {page}
        </unstyled::BackSlide>
    }
}

/// The edge of a page sliding over another, on the side where that shows `beside` it: where the
/// theme tells pieces apart by lines a line, and else that of a slab of glass, as high as the page
/// with what covers the window's edges, where the window's host draws glass. It draws nothing where
/// that doesn't. The page's whole width is of the pane (`EffectPart::Pane`'s `edge`), so a bar over
/// the page is over it wherever the edge is.
#[component]
pub fn PageEdge(
    beside: Beside,
    /// Whether it may be glass.
    #[prop(default = true)]
    glass: bool,
) -> NodeId {
    let theme = use_theme();
    let lined = theme.lined;
    let fill = Prop::dynamic(move || match lined.get() {
        true => ColorRole::Border.resolve(&theme),
        false => ColorRole::None.resolve(&theme),
    });
    let width = create_memo(move || match lined.get() {
        true => Stroke::Hairline.px(),
        false => ONLY,
    });
    // As high as what covers the window's edges too, and at the edge of the page there.
    let insets = |sides: InsetSides| {
        create_memo(move || match lined.get() {
            true => InsetSides::NONE,
            false => sides,
        })
    };
    let along = match beside {
        Beside::Before => Align::Start,
        Beside::After => Align::End,
    };
    let effect = match glass {
        true => page_edge(beside),
        false => Prop::Static(None),
    };
    let edge = view! {
        <primitives::Frame width fill effect takes_insets={insets(InsetSides::VERTICAL)} />
    };
    above_embeds(edge, move || lined.get().then_some(AboveEmbeds::Paints));
    view! {
        <primitives::Frame
            takes_insets={insets(InsetSides::HORIZONTAL)}
            align={Align2::new(along, Align::Stretch)}
        >
            {edge}
        </primitives::Frame>
    }
}
