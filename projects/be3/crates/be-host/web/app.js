// Instantiating an app in the browser: the extension be-wasm-guest-host's
// worker (src/guest.js) loads for an app, which answers the imports that
// worker does not.
//
// An app is the same bindgen-free wasm that V8 runs natively on every other
// platform: its only imports are be3_host, its world's and the be3 gpu abi,
// WASI if it uses it, and, when it was linked against libraries, the libraries,
// which are fetched from beside it and linked to it here (dylink.js). A guest
// is single-threaded (projects/be3/decisions/guests_are_single_threaded.md), so it starts
// no thread. A standalone app is instantiated as it is, with the memory it
// imports or the one it exports (projects/be3/guides/app_libraries.md, "The
// raw app interface"). In a browser the
// abi is answered by be-wasm-gpu-shim, a second module that does have bindgen
// and a real wgpu device in the worker, which draws what the app shows into
// the canvases the page transferred to the worker. The two modules have
// separate memories, so the shim is handed the app's and every import is
// bound straight to the shim's export for it, which reads and writes what a
// pointer points at in the app's memory itself: be3_host's under their own
// names, and each import of the gpu world as `module#name` (be-wasm-ops-bindgen's
// listing of a world's local imports, which the shim exports). A preview the app
// paints leaves the worker as a bitmap of each surface the page exports, and a
// bitmap another worker painted arrives as a texture the app imports.
//
// The worker answers be3_host's frames, wake and panic itself, as it does for a
// type module, and hands the rest to `answer`.
//
// An app's worker (be_sdk::worker, projects/be3/guides/adding_an_app.md, Workers) boots
// through worker.js, which links it here the same way but starts no gpu: it has
// no display, so the shim is loaded only for the linking it does and opens no
// device, and the worker's gpu imports, which it never calls, are bound to a
// shim that answers nothing. A worker is staged under workers/<app id>/, so
// libraries are fetched from beside this file, the bundle root, rather than
// beside the module.

import * as dylink from "./dylink.js";
import * as wasi from "./wasi.js";

function stub(module, name) {
    return () => {
        throw new Error(`an app called ${module}.${name}, which its host does not answer`);
    };
}

// WebAssembly.Module.imports does not report a memory's limits, and a memory
// has to be created with limits the module accepts, so the import section is
// read out of the bytes the worker already fetched. A module that imports no
// memory has null, and is bound to the memory it exports once it is
// instantiated.
function importedMemory(bytes) {
    const view = new DataView(bytes);
    let at = 8;
    const byte = () => view.getUint8(at++);
    const leb = () => {
        let value = 0;
        let shift = 0;
        for (;;) {
            const part = byte();
            value += (part & 0x7f) * 2 ** shift;
            if ((part & 0x80) === 0) {
                return value;
            }
            shift += 7;
        }
    };
    const name = () => {
        const length = leb();
        at += length;
    };
    while (at < view.byteLength) {
        const section = byte();
        const size = leb();
        const end = at + size;
        if (section !== 2) {
            at = end;
            continue;
        }
        const count = leb();
        for (let index = 0; index < count; index += 1) {
            name();
            name();
            const kind = byte();
            if (kind === 0) {
                leb();
            } else if (kind === 1) {
                byte();
                const flags = byte();
                leb();
                if (flags & 1) {
                    leb();
                }
            } else if (kind === 2) {
                const flags = byte();
                const initial = leb();
                const maximum = flags & 1 ? leb() : undefined;
                return { initial, maximum, shared: (flags & 2) !== 0 };
            } else if (kind === 3) {
                byte();
                byte();
            } else if (kind === 4) {
                byte();
                byte();
                leb();
            }
        }
        at = end;
    }
    return null;
}

function answer(wanted, memory, shim, answering) {
    if (wanted.kind === "memory") return memory();
    if (wanted.module === "wasi_snapshot_preview1") return answering[wanted.name] ?? stub(wanted.module, wanted.name);
    const exported = wanted.module === "be3_host" ? wanted.name : `${wanted.module}#${wanted.name}`;
    const call = shim[exported];
    return typeof call === "function" ? call : stub(wanted.module, wanted.name);
}

// Instantiates `app`, linked against its libraries, with WASI and the gpu
// shim, which opens a device only for a module with a display. Answers the
// shim's module. A guest on a page, which shares wasi.js with the page's own
// module, brings a WASI of its own (`wasi`), which answers it instead, and
// wasi.js stays bound to the page's memory. An app its spawner granted files
// has its file calls answered by the files.js worker of that directory, as `/data`:
// `files` is a port to it, which sends the channel to bind (wasi.js's
// bindFiles).
export async function link({ bytes, module: app, guest, imports, initialize, wake, wasi: own, files }, display) {
    const answering = own ?? wasi;
    if (files) {
        if (own) throw new Error("a guest on a page is granted no files");
        const channel = await new Promise((resolve) => (files.onmessage = (event) => resolve(event.data)));
        if (channel.error) throw new Error(channel.error);
        wasi.bindFiles(channel);
    }
    const shimModule = await import(new URL("./block_gpu_shim.js", import.meta.url).href);
    const shim = await shimModule.default();
    if (display) await shimModule.start();
    const identities = dylink.libraries(shimModule, app);
    const libraries = await Promise.all(
        identities.map((identity) => dylink.fetchLibrary(shimModule, identity, import.meta.url)),
    );
    const modules = [...libraries.map(({ module }) => module), app];
    const first = modules[0];
    const imported = importedMemory(libraries[0]?.bytes ?? bytes);
    if (libraries.length > 0 && imported === null) {
        throw new Error("the root library does not import its memory");
    }
    if (imported?.shared) {
        throw new Error(
            "the app imports a shared memory, and a guest is single-threaded (projects/be3/decisions/guests_are_single_threaded.md)",
        );
    }
    let memory = imported === null ? null : new WebAssembly.Memory(imported);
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
    if (first !== app) {
        initialize(runtime.exports);
        const plan = dylink.plan(shimModule, modules, identities, runtime, memory);
        exports = (await dylink.link(modules, plan, runtime, resolve)).exports;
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
