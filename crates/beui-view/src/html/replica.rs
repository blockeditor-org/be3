use crate::components::replica::ReplicaProps;
use crate::reactive::NodeId;
use crate::reactive::on_cleanup;
use beui_core_html::document::create;

use super::bind;

pub(crate) fn replica(props: ReplicaProps) -> NodeId {
    let ReplicaProps { of } = props;
    let element = create("Replica", "div");
    let replica = std::rc::Rc::new(beui_core_html::replica::replica(element));
    let held = std::rc::Rc::clone(&replica);
    bind(of, move |of| held.hold(of));
    on_cleanup(move || replica.release());
    element
}
