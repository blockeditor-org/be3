// Instantiating an app in the browser: the extension be-wasm-guest-host's
// worker (src/guest.js) loads for an app, which answers the imports that
// worker does not.
//
// An app is the same bindgen-free wasm that V8 runs natively on every other
// platform: its only imports are be3:guest/host's (be-wasm-guest-abi), the gpu's,
// WASI if it uses it, and, when it was linked against libraries, the libraries,
// which its spawner hands it compiled, or which are fetched from beside it, and
// linked to it here (dylink.js). A guest
// is single-threaded (projects/be3/decisions/guests_are_single_threaded.md), so it starts
// no thread. A standalone app is instantiated as it is, with the memory it
// imports or the one it exports (projects/be3/guides/app_libraries.md, "The
// raw app interface"). In a browser the
// abi is answered by be-wasm-gpu-shim, a second module that does have bindgen
// and a real wgpu device in the worker, which draws what the app shows into
// the canvases the page transferred to the worker. The two modules have
// separate memories, so the shim is handed the app's and every import is
// bound straight to the shim's export for it, which reads and writes what a
// pointer points at in the app's memory itself, by `module#name` (gpu_imports!,
// the listing be-wasm-canonical-bindgen makes of the gpu world).
// One whose result holds a list calls the app's cabi_realloc for room, so the
// shim is handed that too. A preview the app
// paints leaves the worker as a bitmap of each surface the page exports, and a
// bitmap another worker painted arrives as a texture the app imports.
//
// The worker answers be3:guest/host itself, as it does for a
// type module, and hands the rest to `answer`.
//
// An app's worker (be_sdk::worker, projects/be3/guides/adding_an_app.md, Workers) boots
// through worker.js, which links it here the same way but starts no gpu: it has
// no display, so the shim is loaded only for the linking it does and opens no
// device, and the worker's gpu imports, which it never calls, are bound to a
// shim that refuses them. A worker is staged under workers/<app id>/, so
// libraries are fetched from beside this file, the bundle root, rather than
// beside the module.

import * as dylink from "./dylink.js";
import { fetchModule } from "./fetch_module.js";
import * as wasi from "./wasi.js";

function stub(module, name) {
    return () => {
        throw new Error(`an app called ${module}.${name}, which its host does not answer`);
    };
}

function answer(wanted, memory, shim, answering) {
    if (wanted.kind === "memory") return memory();
    if (wanted.module === "wasi_snapshot_preview1") return answering[wanted.name] ?? stub(wanted.module, wanted.name);
    const call = shim[`${wanted.module}#${wanted.name}`];
    return typeof call === "function" ? call : stub(wanted.module, wanted.name);
}

// The gpu shim, instantiated once in a worker or on a page: its module and its exports.
let gpuShim = null;
function loadShim() {
    gpuShim ??= import(new URL("./block_gpu_shim.js", import.meta.url).href).then(async (module) => ({
        module,
        exports: await module.default(),
    }));
    return gpuShim;
}

const linkedTo = (shim, plan) =>
    Promise.all((plan?.libraries ?? []).map((identity) => dylink.library(shim, identity, import.meta.url)));

// Fetches and compiles the modules `names`, beside this file, and the libraries they are linked to,
// ahead of whatever runs them, which takes each from `be3Ahead` (be-wasm-guest-host's `web::ahead`):
// the page does it for what its host starts, while the host's own module is fetched and compiled.
export function prepare(names) {
    globalThis.be3Ahead ??= new Map();
    for (const name of names) {
        const url = new URL(name, import.meta.url).href;
        const fetched = fetchModule(url);
        globalThis.be3Ahead.set(url, fetched);
        // Whatever runs it, or links to them, hears what failed.
        Promise.all([fetched, loadShim()])
            .then(([{ module }, shim]) => linkedTo(shim.module, dylink.planned(module)))
            .catch(() => {});
    }
}

// Instantiates `app`, linked against its libraries, with WASI and the gpu
// shim, which opens a device only for a module with a display. Answers the
// shim's module. A guest on a page, which shares wasi.js with the page's own
// module, brings a WASI of its own (`wasi`), which answers it instead, and
// wasi.js stays bound to the page's memory. An app its spawner granted files
// has its file calls answered by the files.js worker of that directory, as `/data`:
// `files` is a port to it, which sends the channel to bind (wasi.js's
// bindFiles). `bytes` are the app's own where the worker fetched it, and `handed`
// describes the memory it imports where it was handed one compiled already.
export async function link({ bytes, memory: handed = null, module: app, guest, imports, initialize, capped = (memory) => new WebAssembly.Memory(memory), wake, wasi: own, files }, display) {
    const answering = own ?? wasi;
    if (files) {
        if (own) throw new Error("a guest on a page is granted no files");
        const channel = await new Promise((resolve, reject) => {
            files.onmessage = (event) => resolve(event.data);
            files.onmessageerror = () => reject(new Error("the browser could not hand over the channel to its files"));
        });
        files.close();
        if (channel.error) throw new Error(channel.error);
        wasi.bindFiles(channel);
    }
    const { module: shimModule, exports: shim } = await loadShim();
    if (display) await shimModule.start();
    const plan = dylink.planned(app);
    const libraries = await linkedTo(shimModule, plan);
    const modules = [...libraries.map(({ module }) => module), app];
    const first = modules[0];
    const imported = libraries.length > 0 ? libraries[0].memory : (handed ?? (bytes && dylink.importedMemory(bytes)));
    if (libraries.length > 0 && imported === null) {
        throw new Error("the root library does not import its memory");
    }
    if (imported?.shared) {
        throw new Error(
            "the app imports a shared memory, and a guest is single-threaded (projects/be3/decisions/guests_are_single_threaded.md)",
        );
    }
    let memory = imported === null ? null : capped(imported);
    const current = () => memory;
    const bindMemory = () => {
        guest.memory = memory;
        if (!own) wasi.bindMemory(memory);
        shimModule.bind(memory);
    };
    if (memory !== null) bindMemory();
    shimModule.bind_wake(wake);
    const resolve = (module) => imports(module, (wanted) => answer(wanted, current, shim, answering));
    const runtime = await WebAssembly.instantiate(first, resolve(first));
    let exports = runtime.exports;
    guest.bindRealloc(exports.cabi_realloc);
    shimModule.bind_realloc(guest.realloc);
    if (first !== app) {
        initialize(runtime.exports);
        exports = (await dylink.link(modules, plan, runtime, memory, resolve)).exports;
    } else {
        if (memory === null && exports.memory instanceof WebAssembly.Memory) {
            memory = exports.memory;
            bindMemory();
        }
        initialize(exports);
    }
    guest.exports = exports;
    return shimModule;
}

export async function boot(options) {
    const shimModule = await link(options, true);
    return {
        receive(data) {
            if (data.kind === "show") {
                shimModule.show(data.id, data.canvas, data.surface);
                shimModule.paint();
            } else if (data.kind === "layers") {
                shimModule.layers(data.canvas ?? null, data.width, data.height, data.pieces);
                shimModule.paint();
            } else if (data.kind === "forget") {
                shimModule.forget(data.id);
            } else if (data.kind === "export") {
                shimModule.export_surfaces(Uint32Array.from(data.surfaces));
            } else if (data.kind === "import") {
                shimModule.import_image(BigInt(data.image), data.bitmap);
            } else if (data.kind === "import-pixels") {
                shimModule.import_pixels(BigInt(data.image), data.rgba, data.width, data.height);
            } else if (data.kind === "picture") {
                const bitmap = shimModule.take_picture(data.surface);
                data.port.postMessage(bitmap ?? null, bitmap ? [bitmap] : []);
            } else if (data.kind === "read") {
                shimModule.read_picture(data.surface, data.width, data.height, data.port);
            } else if (data.kind === "unimport") {
                shimModule.forget_image(BigInt(data.image));
            }
        },
        report() {
            const painted = shimModule.paint();
            const [gpu, submit] = shimModule.took();
            const pictures = shimModule.exported();
            const released = Array.from(shimModule.released());
            return {
                fields: { painted, pictures, released, gpu, submit },
                transfer: pictures.map((picture) => picture.bitmap),
                failure: shimModule.failure(),
            };
        },
    };
}
