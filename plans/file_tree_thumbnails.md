# Thumbnails and previews under a root on the web

Depends on: none at the plan level; see each step. (Thumbnails are built under a root natively:
guides/blocks/host.md, "Thumbnails".)

Under a root on the web no thumbnail is drawn or shown: every preview is drawn live
(`Root::passes_pictures` is false). The page's sandbox draws each app in a worker of its own and
hands no surface to another, so be-wasm-root-host's web `Root::offer_surface`, `offer_pixels`
and `read_surface` answer nothing. be-host's own web UI does pass pictures (its web runtime
offers previews as `ImageBitmap`s), so these steps must land before plans/host_as_platform_adapter.md step 16
deletes that UI on the web (`?root=none` and `src/ui`), or the files pane's thumbnails and the
pickers' previews regress there.

## Steps

1. **Pass a picture between workers.** The page offers the placer's worker an `ImageBitmap` of
   a surface (as be-host's own web runtime offers previews) for `offer_surface`, and one made
   from pixels for `offer_pixels`; the placer's gpu imports it by its image id. Done when: a web host
   test under the root shows a preview drawn from another app's surface. Crates:
   be-wasm-root-host, be-wasm-gpu-shim, be-host-runtime (`web.rs`, `web/worker.rs`).
2. **Read one back.** `read_surface` reads the painted part of a surface back as RGBA from its
   worker, for `keep-thumbnail`. Done when: a web host test under the root keeps a thumbnail. Depends
   on: step 1.
3. **Turn it on.** `Root::passes_pictures` answers true on the web, and the native thumbnail host
   test has a web counterpart (`web-test/`). Depends on: step 2.
