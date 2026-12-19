//! A guest's platform (the block stack's instance): what it starts runs on its executor.

use std::future::Future;

pub trait Request<T>: Future<Output = T> + 'static {}

impl<T, F: Future<Output = T> + 'static> Request<T> for F {}

pub fn spawn_request(request: impl Request<()>) {
    be_wasm_ops::guest::spawn(request);
}
