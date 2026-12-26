# be3:gpu is wasi:webgpu

Depends on: none.

projects/be3/decisions/be3_gpu_is_wasi_webgpu.md: an app's gpu is wasi:webgpu 0.3.0-rc.2 (pinned and
fetched, never copied into the repository), beside a small `be3:gpu/host` interface for
surfaces and shared images (projects/be3/guides/app_libraries.md, "The gpu"). What is left; each step lands
on its own.

## Taking a later wasi:webgpu

Not a step: what any step that moves the pin does. When upstream moves (a new release candidate
or a release), change the `http_file`'s URL to the new commit and its `sha256` and `size_bytes`
to the new file's, regenerate, and fix the host and guest; record the version in
projects/be3/decisions/be3_gpu_is_wasi_webgpu.md. Rust that names the interface's module takes it from
`be_wasm_gpu_host::canonical::webgpu::MODULE`; what cannot names the version itself, and changes with
it:

- the WIT that imports or uses it: be-wasm-gpu-abi's `wit/world.wit`, `wit/host.wit` and
  `wit/tickets.wit`, whose funcs follow the async ones they stand in for;
- the raw app, which is wat: be-wasm-host's `src/tests/standalone.wat`.

The file is not in the repository. To read it, build its target and open the path buck2
prints (projects/be3/guides/app_libraries.md, "The gpu", says the same):

```sh
./scripts/buck build //projects/be3/crates/be-wasm-gpu-abi:webgpu.wit --show-output
```

## Steps

### 1. Asynchronous pipelines in the browser

Blocked upstream, on wgpu. Natively the host makes `create-*-pipeline-async`'s pipelines on
threads of the app's own (be-wasm-gpu-host's `webgpu/pipelines.rs`); in a browser the shim
makes them at once. Making them through the browser's `createRenderPipelineAsync` and
`createComputePipelineAsync` needs wgpu's webgpu backend to give the browser's objects for
shader modules and pipeline layouts and to make a `wgpu::RenderPipeline` from the browser's; it
does neither today (`as_webgpu` covers only devices, queues, buffers, textures and views). Take
it once wgpu can do both.

## Not in wasi:webgpu, and deferred

External textures and `copyExternalImageToTexture` (projects/be3/plans/deferred/app_external_textures.md):
when they come, they go in `be3:gpu/host`.

Multiview, which WebGPU lacks and headsets gain from: it goes in `be3:gpu/host`. What it takes is
in projects/be3/plans/space_in_a_guest.md, The design.

Wide-gamut and HDR displays: no display the host draws on shows display-p3 or extended range
yet, so be-wasm-gpu-host's `looks.rs` clips such a canvas to sRGB. When one does, its
compositor shows the canvas as it is instead.

### 2. A wait for the GPU holds up every app's calls (upstream, wgpu)

`wgpu_core::device::Device::poll` (30.0.2) waits for the GPU while it holds the device's snatch lock
as a reader. Destroying a buffer or a texture takes that lock exclusively, and behind it every other
call on the device waits too, on whichever thread, so an app that waits for its GPU work holds up
the others, which share the device. Waiting on the fence before taking the lock ends that. Shown by
a test in which one thread submits long compute work and polls for it while another creates and
destroys buffers: they take as long as the work without the change. Destroying is what shows it;
dropping a bind group does not take the lock. With lavapipe it changed little live, as the driver's
own queue lock makes the same calls wait, so it is not patched here. Done when: it is reported to
wgpu, and this step is gone.
