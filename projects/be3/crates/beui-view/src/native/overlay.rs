use crate::components::overlay::OverlayProps;
use crate::reactive::Get;
use crate::reactive::Scope;
use crate::reactive::create_binding;
use crate::reactive::create_effect;
use crate::reactive::owner_scope;
use crate::reactive::store;
use crate::reactive::untrack;
use beui_core::current::with_document;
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
    create_binding(move || {
        let trigger = trigger.get();
        with_document(|document| document.set_overlay_trigger(overlay, trigger))
    });
    create_binding(move || {
        let anchor = anchor.get();
        with_document(|document| document.set_overlay_anchor(overlay, anchor))
    });
    create_binding(move || {
        let bounds = bounds.get();
        with_document(|document| document.set_overlay_bounds(overlay, bounds))
    });
    create_binding(move || {
        let beak = beak.get();
        with_document(|document| document.set_overlay_beak(overlay, beak))
    });
    create_binding(move || {
        let window = window.get();
        with_document(|document| document.set_overlay_window(overlay, window))
    });
    create_binding(move || {
        let shuts_out = shuts_out.get();
        with_document(|document| document.set_overlay_shuts_out(overlay, shuts_out))
    });
    create_binding(move || {
        let radius = scrim_radius.get();
        with_document(|document| document.set_overlay_scrim_radius(overlay, radius))
    });
    create_binding(move || {
        let shown_in = shown_in.get();
        with_document(|document| document.set_overlay_shown_in(overlay, shown_in))
    });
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
