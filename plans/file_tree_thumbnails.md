# Thumbnails on the web

Depends on: none. (Thumbnails are built under a root natively: guides/blocks/host.md,
"Thumbnails".)

Under a root on the web no thumbnail is drawn or shown: every preview is drawn live
(`Root::passes_pictures` is false). The page's sandbox draws each app in a worker of its own and
hands no surface to another, so be-wasm-root-host's web `Root::offer_surface`, `offer_pixels`
and `read_surface` answer nothing.

## Steps

1. **Pass a picture between workers.** The page offers the placer's worker an `ImageBitmap` of
   a surface (as be-host's own web runtime offers previews) for `offer_surface`, and one made
   from pixels for `offer_pixels`; the placer's gpu imports it by its image id.
2. **Read one back.** `read_surface` reads the painted part of a surface back as RGBA from its
   worker, for `keep-thumbnail`.
3. **Turn it on.** `Root::passes_pictures` answers true on the web, and a host test runs the
   thumbnail test there if the web gets host tests.
