use std::cell::Cell;

use be_sdk_api::{ScreenId, ViewPlacement};
use be_sdk_app_host::accessibility::{DOCUMENT_SHIFT, Grafted, Placing};
use beui::accesskit::Action;
use beui::native::accessibility::Fragment;
use beui::{ActionGroup, ActionInfo};

use super::runtime;

const _: () = assert!(
    DOCUMENT_SHIFT == beui::native::accessibility::DOCUMENT_SHIFT,
    "a graft's host ids are in beui's documents"
);

thread_local! {
    static DESCRIBING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn describing() -> bool {
    DESCRIBING.with(Cell::get)
}

struct Region {
    app: String,
    screen: ScreenId,
    document: u32,
    fragment: Fragment,
    actions: ActionGroup,
}

pub fn describe(context: &beui::native::Context) {
    let on = context.accessibility().active()
        && (context.drive().automated() || context.accessibility().requested());
    let was = DESCRIBING.with(|describing| describing.replace(on));
    if !on {
        return;
    }
    if !was {
        context.request_repaint();
    }
    let mut regions = Vec::new();
    runtime::each(|runtime| {
        // A stopped app describes nothing: its views show why it stopped in place of what it
        // last described, which a screen reader is not to read as if it still ran.
        if runtime.error().is_some() {
            return;
        }
        let app = runtime.id().to_owned();
        let name = runtime.name().to_owned();
        let placements: Vec<_> = runtime
            .placements
            .iter()
            .filter(|((instance, view), _)| {
                runtime
                    .instances
                    .view_placement(*instance, *view)
                    .is_some_and(ViewPlacement::reports)
            })
            .map(|((instance, region), placed)| {
                (
                    *instance,
                    *region,
                    placed.rect,
                    placed.clip,
                    placed.zoom,
                    false,
                    placed.inert,
                )
            })
            .collect();
        let anchored: Vec<_> = placements
            .iter()
            .flat_map(|(instance, region, .., inert)| {
                runtime
                    .instances
                    .anchored_views(*instance, *region)
                    .into_iter()
                    .map(|(view, rect, bounds)| (*instance, view, rect, bounds, 1.0, true, *inert))
            })
            .collect();
        for (instance, region, rect, clip, zoom, anchored, inert) in
            placements.into_iter().chain(anchored)
        {
            let title =
                (!anchored && !super::docks::is_bar(instance, region.0)).then_some(name.as_str());
            let Some(described) = runtime.instances.described(instance, region) else {
                continue;
            };
            let document = described.tree.document();
            let screen = described.screen;
            if inert {
                context.accessibility().take_actions(document);
                continue;
            }
            let requests: Vec<_> = context
                .accessibility()
                .take_actions(document)
                .into_iter()
                .filter_map(|request| described.tree.app_request(request))
                .collect();
            let Grafted { nodes, root, focus } = described.tree.grafted(
                Placing {
                    title,
                    area: rect.intersect(clip),
                    transform: be_sdk_api::accesskit::Affine::translate((
                        rect.min.x.into(),
                        rect.min.y.into(),
                    )) * be_sdk_api::accesskit::Affine::scale(zoom.into()),
                },
                described.focused,
                !context.accessibility().known(document),
            );
            let fragment = Fragment::new(nodes, root, focus);
            let actions = ActionGroup {
                name: name.clone(),
                window: None,
                actions: described
                    .actions
                    .iter()
                    .map(|action| ActionInfo {
                        id: action.id.clone(),
                        label: action.label.clone(),
                        glyph: action.glyph.clone(),
                        shortcut: action.shortcut,
                        enabled: action.enabled,
                        checked: action.checked,
                        live: action.live,
                    })
                    .collect(),
            };
            regions.push(Region {
                app: app.clone(),
                screen,
                document,
                fragment,
                actions,
            });
            for request in requests {
                if matches!(
                    request.action,
                    Action::Focus | Action::Click | Action::SetValue | Action::ReplaceSelectedText
                ) {
                    runtime.instances.request_focus(screen);
                    runtime::mark(&app);
                }
                runtime.node_action(screen, request);
            }
        }
    });
    regions.sort_by_key(|region| region.document);
    for (_, requested) in context.actions().pending() {
        let (pane, id) = match requested.split_once(beui_layer_drive::PANE) {
            Some((pane, id)) => (Some(pane), id),
            None => (None, requested.as_str()),
        };
        let offers = |region: &&Region, live: bool| {
            pane.is_none_or(|pane| region.actions.name == pane)
                && region
                    .actions
                    .actions
                    .iter()
                    .any(|action| action.id == id && (action.live || !live))
        };
        let owner = regions
            .iter()
            .rev()
            .find(|region| offers(region, true))
            .or_else(|| regions.iter().rev().find(|region| offers(region, false)));
        if let Some(owner) = owner {
            let screen = owner.screen;
            let id = id.to_owned();
            runtime::with(&owner.app, |runtime| runtime.run_action(screen, id));
            context.actions().ran(&requested);
        }
    }
    for region in regions {
        context
            .accessibility()
            .publish(region.document, region.fragment);
        context.actions().publish(region.actions);
    }
}
