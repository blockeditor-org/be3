use crate::components::overlay::OverlayProps;
use crate::native::reactive::bind_prop;
use crate::reactive::Get;
use crate::reactive::Scope;
use crate::reactive::create_binding;
use crate::reactive::create_effect;
use crate::reactive::owner_scope;
use crate::reactive::store;
use crate::reactive::untrack;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;
use beui_types::Placement;
use std::cell::RefCell;

struct Mounted {
    content: NodeId,
    /// Owns the content while it is shown; dropping it disposes the content.
    _scope: Scope,
}

pub(crate) fn overlay(props: OverlayProps) -> NodeId {
    let OverlayProps {
        anchor,
        placement,
        bounds,
        scrim,
        scrim_radius,
        inert_below,
        takes_input,
        shuts_out,
        pieces,
        level,
        contains_focus,
        shown_in,
        trigger,
        pointer,
        beak,
        window,
        on_report,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        open,
        content,
    } = props;
    let first = anchor.get_untracked();
    let overlay = with_document(|document| {
        let overlay = document.create_overlay(first, Placement::BELOW_START);
        document.set_overlay_pointer(overlay, pointer);
        document.set_overlay_on_report(overlay, on_report);
        document.set_overlay_on_escape(overlay, on_escape);
        document.set_overlay_on_press_outside(overlay, on_press_outside);
        overlay
    });
    with_document(|document| {
        document.set_overlay_on_closed_with_parent(overlay, on_closed_with_parent)
    });
    bind_prop(overlay, trigger, Document::set_overlay_trigger);
    bind_prop(overlay, anchor, Document::set_overlay_anchor);
    bind_prop(overlay, bounds, Document::set_overlay_bounds);
    bind_prop(overlay, beak, Document::set_overlay_beak);
    bind_prop(overlay, window, Document::set_overlay_window);
    bind_prop(overlay, shuts_out, Document::set_overlay_shuts_out);
    bind_prop(overlay, pieces, Document::set_overlay_pieces);
    bind_prop(overlay, scrim_radius, Document::set_overlay_scrim_radius);
    bind_prop(overlay, shown_in, Document::set_overlay_shown_in);
    create_binding(move || {
        let (placement, scrim, contains_focus) =
            (placement.get(), scrim.get(), contains_focus.get());
        let (inert_below, takes_input, level) = (inert_below.get(), takes_input.get(), level.get());
        with_document(|document| {
            document.set_overlay_placement(overlay, placement);
            document.set_overlay_scrim(overlay, scrim);
            document.set_overlay_contains_focus(overlay, contains_focus);
            document.set_overlay_inert_below(overlay, inert_below);
            document.set_overlay_takes_input(overlay, takes_input);
            document.set_overlay_level(overlay, level);
        })
    });
    let shown = open;
    let owner = owner_scope().expect("an overlay is built inside a scope");
    let mounted = store(RefCell::new(None::<Mounted>));
    create_effect(move || {
        let shown = shown.get();
        untrack(|| {
            let held = mounted.value();
            let mut held = held.borrow_mut();
            if shown {
                let content = match held.as_ref() {
                    Some(held) => held.content,
                    None => {
                        let scope = owner.run(Scope::detached);
                        let built = scope.context().run(|| content.call());
                        *held = Some(Mounted {
                            content: built,
                            _scope: scope,
                        });
                        built
                    }
                };
                with_document(|document| {
                    document.set_overlay_content(overlay, Some(content));
                    document.open_overlay(overlay);
                });
                return;
            }
            with_document(|document| {
                document.close_overlay(overlay);
                document.set_overlay_content(overlay, None);
            });
            drop(held.take());
        });
    });
    overlay.id()
}
