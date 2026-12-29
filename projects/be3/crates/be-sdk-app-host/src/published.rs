//! Which of the app protocol's interfaces an app reaches as published ones
//! (`be_sdk_api::is_published`): the watches and calls of extensions its manifest may be granted.

use be_sdk_api::ops::{Method, MethodId, OpKind, Started};

/// The published watch `method` opens, if it is one.
pub fn watching(method: MethodId) -> Option<Method> {
    published(method).filter(|method| method.op == OpKind::Watched)
}

fn published(method: MethodId) -> Option<Method> {
    be_sdk_api::editor_app::method(method)
        .filter(|method| be_sdk_api::is_published(method.interface()))
}

/// The published interface a call belongs to, if it is a published one's.
pub fn interface_of(started: &Started) -> Option<&'static str> {
    published(started.method).map(|method| method.interface())
}
