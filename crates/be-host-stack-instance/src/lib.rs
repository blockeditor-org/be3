//! The block stack's instance (plans/host_as_platform_adapter.md, step 5d3): a standalone
//! module, linked with wasi-libc whole as SQLite needs, that serves `be3:stack`
//! (crates/be-wasm-stack-api) from be-host-stack's `instance::Stack`, its editors through
//! be-host-blocks' `StackEditors`, its core through be-host-core's `InstanceCore` and the settings
//! the host applies through its `InstanceSettings`. The root spawns it with a directory, timers and the sandbox
//! granted, and a network for an account with a server.

/// The id its manifest gives it.
pub const APP_ID: &str = "be3.stack";

/// Its entry point's name among the staged files.
pub const ENTRY: &str = "stack.wasm";

#[cfg(target_arch = "wasm32")]
mod entry {
    use be_host_blocks::stack_editors::StackEditors;
    use be_host_stack::instance::Stack;
    use be_wasm_guest_abi::{Flow, Guest, Waker};
    use be_wasm_ops::guest::Executor;

    /// The stack's instance, stepped as its spawner sends it calls.
    pub struct Entry {
        executor: Executor,
        stack: Stack,
    }

    impl Guest for Entry {
        fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
            let stack = Stack::new(
                StackEditors::default(),
                be_host_core::instance::InstanceSettings::default(),
                Box::new(be_host_core::instance::InstanceCore::open),
            );
            let executor = stack.executor();
            executor.set_waker(move || waker.wake());
            Ok(Self { executor, stack })
        }

        fn step(
            &mut self,
            inbound: Vec<Vec<u8>>,
            _: bool,
            outbound: &mut Vec<Vec<u8>>,
        ) -> Result<Flow, String> {
            self.stack.step(&self.executor, inbound, outbound)?;
            Ok(Flow::Running)
        }
    }
}

#[cfg(target_arch = "wasm32")]
be_wasm_guest_abi::guest!(entry::Entry);
