# Catching panics in the accessibility adapters' platform callbacks

Depends on: none.

An app's tree reaches the platform only through be-sdk-app-host's `Graft`, which refuses or
repairs what AccessKit's consumer panics on (projects/be3/guides/apps/editor.md, Accessibility). As defense
in depth against a case it misses, a panic in AccessKit could stop the screen reader's view of
the window rather than the host. That cannot be done from be-host's side: the panics happen in
callbacks the platform makes into AccessKit's adapters, not under be-host's calls. These are
`accesskit_windows`' UI Automation COM methods (`IRawElementProviderSimple`, the fragment and
text pattern providers, and `ITextRangeProvider`'s methods), `accesskit_unix`'s AT-SPI D-Bus
interfaces served on zbus's executor, `accesskit_macos`' NSAccessibility methods, and
`accesskit_android`'s JNI entry points (`populate_node_info`, `traverse_text`, actions). A panic
unwinding out of their `extern "system"`/`extern "C"` functions aborts the process, and a
`catch_unwind` around beui-platform-winit's `update_if_active` covers only the update path.

## Steps

1. **Vendor the adapters and catch each callback's panics.** The adapters are vendored with
   each platform callback's body wrapped in `catch_unwind(AssertUnwindSafe(..))`, answering the
   platform's "element not available" error (`UIA_E_ELEMENTNOTAVAILABLE`, a D-Bus error, `nil`,
   a null or false over JNI). After a caught panic the adapter's tree is treated as poisoned: it
   answers nothing more until the next whole update (`TreeUpdate::tree` set, which beui's
   platform sends when it resets accessibility), since the consumer's state may have been left
   mid-change. Kept small enough to carry across AccessKit upgrades, or offered upstream.
   Done when: a test on Linux
   (`accesskit_unix`) makes the consumer panic in a callback and sees the host keep running, the
   callback answer the error, and the tree answer again after a whole update; the Windows, macOS
   and Android adapters get the same wrapping, compile-checked and reviewed only.
