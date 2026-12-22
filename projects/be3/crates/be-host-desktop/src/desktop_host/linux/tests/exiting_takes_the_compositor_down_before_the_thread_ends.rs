use super::*;

#[test]
fn exiting_takes_the_compositor_down_before_the_thread_ends() {
    let document = started();
    assert!(
        Linux::running(),
        "the compositor starts on the GPU it is given"
    );
    assert!(windows().is_some());

    Linux::exiting();
    assert!(
        !Linux::running(),
        "the compositor, with the GPU textures and Wayland clients it holds, is gone once the host \
         has exited, rather than left for the thread's destructors at process exit"
    );
    assert!(
        windows().is_none(),
        "the window list, whose drawings hold GPU buffers, is gone too"
    );
    drop(document);
}
