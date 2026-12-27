use crate::components::root::Root;
use crate::components::root::RootProps;
use crate::reactive::Get;
use crate::reactive::create_effect;

pub(crate) fn root(props: RootProps) -> Root {
    let RootProps {
        clear_color,
        title,
        system_bars,
        ready,
        children,
    } = props;
    // The page's own elements show as they are made.
    let _ = (system_bars, ready);
    create_effect(move || beui_core_html::run::set_background(clear_color.get()));
    if let Some(title) = title {
        create_effect(move || beui_core_html::page::set_title(&title.get()));
    }
    Root::holding_child(children)
}
