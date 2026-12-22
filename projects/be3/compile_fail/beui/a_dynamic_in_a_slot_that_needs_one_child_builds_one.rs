use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

#[component]
fn Case(outer: Prop<bool>, inner: Prop<bool>) -> NodeId {
    view! {
        <Card>
            <Dynamic value={outer}>|_: bool|
                <Show value={inner}>
                    <Frame />
                </Show>
            </Dynamic>
        </Card>
    } //~ ERROR give each branch exactly one root (a `Show` its `fallback` too)
}
