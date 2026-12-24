// Linking an app to the libraries it needs, in a browser.
//
// A linked app (projects/be3/guides/app_libraries.md) names the libraries in its closure,
// in dependency order, by the SHA-256 of each module: the first is the root,
// linked at fixed addresses with std and wasi-libc, and each one after it, the
// app last, is a position-independent module that imports what the modules
// below it have: their functions by name from "env", the addresses of their
// data through "GOT.mem" and the table slots of their functions through
// "GOT.func". Where everything goes is planned by projects/be3/crates/be-wasm-dylink, the
// same plan projects/be3/crates/be-wasm-host carries out natively on V8 through the same
// WebAssembly API, called from Rust. The app worker reaches the planner
// through be-wasm-gpu-shim; this only carries the plan out. A guest is
// single-threaded (projects/be3/decisions/guests_are_single_threaded.md), so it is linked
// once, on its one thread.

const TABLE = "__indirect_function_table";
const STACK_POINTER = "__stack_pointer";
const PAGE_SIZE = 65536;

function names(entries) {
    return entries.map(({ name }) => name);
}

/** The libraries a module needs, root first; none for a standalone module. */
export function libraries(shim, module) {
    return shim.libraries(named(shim, WebAssembly.Module.exports(module)));
}

/** The names of `entries` the planner reads by name (`named_export_prefixes`). */
function named(shim, entries) {
    const prefixes = shim.named_export_prefixes();
    return names(entries).filter((name) => prefixes.some((prefix) => name.startsWith(prefix)));
}

/**
 * The library named identity, compiled, with the limits of the memory it
 * imports (null for none): the one this worker or page was handed or fetched
 * before, which it hands on to the workers it starts (be-wasm-guest-host), or
 * one fetched now.
 */
export async function library(shim, identity, near) {
    const libraries = (globalThis.be3Libraries ??= new Map());
    if (!libraries.has(identity)) {
        if (!fetching.has(identity)) {
            const fetched = fetchLibrary(shim, identity, near).then((library) => libraries.set(identity, library));
            fetching.set(identity, fetched.finally(() => fetching.delete(identity)));
        }
        await fetching.get(identity);
    }
    return libraries.get(identity);
}

// The libraries being fetched, by identity: a second asker waits for the first's.
const fetching = new Map();

/**
 * The module at url, compiled, and its bytes. The compile streams, which lets the browser keep
 * the compiled code for the next page that fetches the same module; where it cannot (a server
 * that says another type), the bytes compile without.
 */
export async function fetchModule(url) {
    const response = await fetch(url);
    if (!response.ok) {
        throw new Error(`${url} could not be fetched: ${response.status}`);
    }
    const [bytes, compiled] = await Promise.all([
        response.clone().arrayBuffer(),
        WebAssembly.compileStreaming(response).catch(() => null),
    ]);
    return { module: compiled ?? (await WebAssembly.compile(bytes)), bytes };
}

/**
 * Fetches and compiles the library named identity from beside near, refusing
 * one whose bytes do not hash to its name.
 */
async function fetchLibrary(shim, identity, near) {
    const { module, bytes } = await fetchModule(new URL(shim.library_file_name(identity), near));
    await checkLibrary(shim, bytes, identity);
    const memory = importedMemory(bytes);
    release(bytes);
    return { module, memory };
}

/**
 * Frees `bytes` now rather than at the next garbage collection. A worker that
 * has linked its app idles until it is asked for something, and V8 collects
 * only as a worker allocates, so the bytes of the modules it fetched (some
 * 100 MB for an app's libraries) would stay in memory for its life. Detaching
 * the buffer frees them at once; the compiled modules keep copies of their own.
 */
export function release(bytes) {
    bytes.transfer(0);
}

// WebAssembly.Module.imports does not report a memory's limits, and a memory
// has to be created with limits the module accepts, so the import section is
// read out of the module's bytes. A module that imports no
// memory has null, and is bound to the memory it exports once it is
// instantiated.
export function importedMemory(bytes) {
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

/**
 * Refuses a library whose SHA-256 is not its identity. The browser's own
 * digest is native and reads the bytes where they are; the shim's, for a page
 * with no crypto.subtle (one served over plain HTTP from another machine),
 * copies them into its memory and hashes them in wasm, about a second for a
 * 30 MB library on a cold start.
 */
async function checkLibrary(shim, bytes, identity) {
    if (!globalThis.crypto?.subtle) {
        shim.check_library(new Uint8Array(bytes), identity);
        return;
    }
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const hex = Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
    if (hex !== identity) {
        throw new Error(`the library ${identity} could not be loaded: its SHA-256 is ${hex}, not the ${identity} it is named by`);
    }
}

/**
 * A module as the planner reads it (be-wasm-dylink's `Described`): of the functions and globals
 * it exports, only those some module of the closure imports (`wanted`), and of its other
 * exports only those the planner reads by name. A library exports every symbol it defines,
 * hundreds of thousands, which the shim's memory would keep room for after.
 */
function describe(shim, module, name, wanted) {
    const functions = [];
    const globals = [];
    const exports = WebAssembly.Module.exports(module);
    for (const { name: exported, kind } of exports) {
        if (!wanted.has(exported)) continue;
        if (kind === "function" || kind === "tag") {
            functions.push(exported);
        } else if (kind === "global") {
            globals.push(exported);
        }
    }
    return {
        name,
        imports: WebAssembly.Module.imports(module).map(({ module: from, name: imported }) => [from, imported]),
        functions,
        globals,
        exports: named(shim, exports),
    };
}

/**
 * Lays out every module above the root: its data in pages the memory grows by
 * before any of its code runs, its functions in the root's table after the
 * root's own, and a slot for every function an address is taken of.
 */
export function plan(shim, modules, identities, root, memory) {
    const wanted = new Set(
        modules.flatMap((module) => WebAssembly.Module.imports(module).map(({ name }) => name)),
    );
    const described = JSON.stringify(
        modules.map((module, index) =>
            describe(
                shim,
                module,
                index === modules.length - 1 ? "the app" : `the library ${identities[index]}`,
                wanted,
            ),
        ),
    );
    const pages = shim.link_pages(described);
    let had;
    try {
        had = memory.grow(pages);
    } catch {
        throw new Error("the memory could not grow to hold the app");
    }
    const placed = had * PAGE_SIZE;
    return JSON.parse(shim.link_plan(described, placed, root.exports[TABLE].length));
}

function constant(value, mutable) {
    return new WebAssembly.Global({ value: "i32", mutable }, value);
}

function exported(instance, name) {
    const value = instance.exports[name];
    if (value === undefined) {
        throw new Error(`${name} is imported, and the module the plan names does not export it`);
    }
    return value;
}

function fillSlots(plan, table, instance, module) {
    for (const { slot, module: definer, name } of plan.slots) {
        if (definer === module) {
            table.set(slot, exported(instance, name));
        }
    }
}

/**
 * Links every module above the root, by the plan: relocates each one's data
 * and runs its constructors. host(module) gives the imports neither the plan
 * nor the other modules answer: WASI, the be3 abi and the memory. Answers the
 * app's instance. Each is instantiated asynchronously, as a page's main thread
 * must instantiate a module past 8MB (a root linked on the page).
 */
export async function link(modules, plan, root, host) {
    const table = root.exports[TABLE];
    table.grow(plan.tableGrow);
    fillSlots(plan, table, root, 0);
    const instances = [root];
    for (const [at, module] of modules.slice(1).entries()) {
        const index = at + 1;
        const placed = plan.modules[index];
        const imports = host(module);
        const own = [];
        WebAssembly.Module.imports(module).forEach(({ module: from, name }, position) => {
            const group = (imports[from] ??= { __proto__: null });
            const { kind, value } = placed.imports[position];
            if (kind === "table") {
                group[name] = table;
            } else if (kind === "stackPointer") {
                group[name] = root.exports[STACK_POINTER];
            } else if (kind === "constant") {
                group[name] = constant(value, false);
            } else if (kind === "functionSlot") {
                group[name] = constant(value, true);
            } else if (kind === "function") {
                group[name] = exported(instances[value], name);
            } else if (kind === "address") {
                group[name] = constant(0, true);
                if (value < index) {
                    group[name].value = plan.modules[value].memoryBase + exported(instances[value], name).value;
                } else {
                    own.push([name, group[name]]);
                }
            }
        });
        const instance = await WebAssembly.instantiate(module, imports);
        for (const [name, global] of own) {
            global.value = placed.memoryBase + exported(instance, name).value;
        }
        fillSlots(plan, table, instance, index);
        instance.exports.__wasm_apply_data_relocs?.();
        instance.exports.__wasm_call_ctors?.();
        instances.push(instance);
    }
    return instances[instances.length - 1];
}
