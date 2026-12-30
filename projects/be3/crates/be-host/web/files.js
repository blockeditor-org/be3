// The file system the host's WASI calls reach in a browser.
//
// be-host keeps its state in files on every platform: the object store's
// directory, the refs database and the host state's database. In a browser
// those live in the origin private file system (OPFS), whose only synchronous
// way in, a FileSystemSyncAccessHandle, has to be opened asynchronously and
// only from a worker. A WASI call is synchronous, and the host's worker
// (be-worker.js) and its threads make them, never the page, so this worker owns
// every handle and answers each call: wasi.js forwards a call's name and
// arguments through a shared buffer and waits, and this worker reads and writes
// what the call points at in the host's worker's memory itself.
//
// The page starts it before the module (host.js) and hands it the host's
// worker's memory once that worker has made it (threads.js), and that worker
// binds wasi.js's channel before its first call, so the first path it opens
// already finds the one preopened directory, "/".
// Nothing else in the origin opens these files: the page holds a Web Lock for
// as long as it runs, and a second tab waits for it, so handles stay open
// between calls rather than being reopened for every one.
//
// Where the origin private file system is unavailable, as in some private
// windows, the same calls are answered from memory, and nothing survives a
// reload.
//
// The guests granted one directory (apps' instances their spawners granted it,
// app.js) share one such worker, which be-wasm-guest-host's page side starts
// for the first of them and ends with the last: its preopened directory is that
// directory of the origin private file system (`directory`), named as each guest
// sees it (`preopen`, `/data`), so two live guests granted it reach the same
// files through the same handles, as natively they reach the one directory.
// A guest that spawns others hands them directories inside its own, so they are
// answered here too, through a port each spawner reaches this worker by (`nest`):
// a spawner and what it spawned hold one file open together, as natively, which
// two workers, each with sync access handles of its own, could not.
// Since a guest's memory is never shared, what its calls point at is in a
// window of shared memory its wasi.js copies through (guestForward), which this
// worker makes for each guest in the memory's place. Each caller has its own
// descriptors, and calls are answered one at a time, whichever caller made them.

import { FILE_CALLS, CONTROL, WINDOW } from "./wasi.js";

// WASI errno values.
const SUCCESS = 0;
const EBADF = 8;
const EBUSY = 10;
const EEXIST = 20;
const EINVAL = 28;
const EIO = 29;
const EISDIR = 31;
const ENOENT = 44;
const ENOSPC = 51;
const ENOTDIR = 54;
const ENOTEMPTY = 55;
const ENOTSUP = 58;

// WASI filetype values.
const FILETYPE_DIRECTORY = 3;
const FILETYPE_REGULAR_FILE = 4;

// path_open's oflags.
const OFLAGS_CREAT = 1;
const OFLAGS_DIRECTORY = 2;
const OFLAGS_EXCL = 4;
const OFLAGS_TRUNC = 8;

// fdflags.
const FDFLAGS_APPEND = 1;

const PREOPEN = 3;

// What the call being answered is the caller's (`enter`): the name it sees its
// preopened directory by, its memory (or the window standing in for it), and its
// descriptors.
let preopenName = new TextEncoder().encode("/");
// How many of a path's parts name its preopened directory, which `..` does not
// leave.
let own = 0;

// Sync access handles kept open with no descriptor on them. Each holds the
// file open, so the least recently used are closed beyond this many.
const IDLE_HANDLES = 256;

/** @type {WebAssembly.Memory | {buffer: SharedArrayBuffer} | null} */
let memory = null;

// One caller this worker answers: be-host's own worker, or a guest, whose
// preopened directory is at `parts` under the root.
class Caller {
    constructor(preopen, parts = []) {
        this.own = parts.length;
        // The guests it spawned, by the id it names each by, and the ports it asks
        // for them through.
        this.guests = new Map();
        this.ports = [];
        this.preopenName = new TextEncoder().encode(preopen);
        this.memory = null;
        this.ready = new Promise((resolve) => (this.bound = resolve));
        // Descriptors from 4 up; 3 is the preopened root.
        this.descriptors = new Map([[PREOPEN, { kind: "directory", parts }]]);
        this.next = PREOPEN + 1;
        this.gone = false;
    }

    bind(memory) {
        this.memory = memory;
        this.bound();
    }
}

// The guests the page started, by the id it names each by.
/** @type {Map<number, {caller: Caller, control: Int32Array}>} */
const guests = new Map();

// The call answered last finishes before the next begins, so the caller's state
// (`enter`) stays the one it made through its awaits.
let turn = Promise.resolve();

class Failure extends Error {
    constructor(errno) {
        super(`errno ${errno}`);
        this.errno = errno;
    }
}

function errnoOf(error) {
    if (error instanceof Failure) {
        return error.errno;
    }
    switch (error?.name) {
        case "NotFoundError":
            return ENOENT;
        case "TypeMismatchError":
            return ENOTDIR;
        case "InvalidModificationError":
            return ENOTEMPTY;
        case "NoModificationAllowedError":
            return EBUSY;
        // A name the origin private file system refuses (`..`, a separator in it).
        case "TypeError":
            return EINVAL;
        case "QuotaExceededError":
            return ENOSPC;
        default:
            console.error("a file call failed", error);
            return EIO;
    }
}

// The same calls in memory, shaped like the parts of the origin private file
// system this worker uses.
class MemoryFile {
    kind = "file";
    bytes = new Uint8Array(0);
    size = 0;

    async createSyncAccessHandle() {
        const file = this;
        return {
            read(target, { at }) {
                const count = Math.max(0, Math.min(target.length, file.size - at));
                target.set(file.bytes.subarray(at, at + count));
                return count;
            },
            write(source, { at }) {
                file.reserve(at + source.length);
                file.bytes.set(source, at);
                file.size = Math.max(file.size, at + source.length);
                return source.length;
            },
            getSize: () => file.size,
            truncate(size) {
                file.reserve(size);
                file.bytes.fill(0, Math.min(size, file.size), size);
                file.size = size;
            },
            flush() {},
            close() {},
        };
    }

    reserve(size) {
        if (size <= this.bytes.length) {
            return;
        }
        const grown = new Uint8Array(Math.max(size, this.bytes.length * 2));
        grown.set(this.bytes.subarray(0, this.size));
        this.bytes = grown;
    }
}

class MemoryDirectory {
    kind = "directory";
    children = new Map();

    child(name, kind, create, made) {
        const found = this.children.get(name);
        if (found) {
            if (found.kind !== kind) {
                throw new DOMException("", "TypeMismatchError");
            }
            return found;
        }
        if (!create) {
            throw new DOMException("", "NotFoundError");
        }
        const child = made();
        this.children.set(name, child);
        return child;
    }

    async getDirectoryHandle(name, options) {
        return this.child(name, "directory", options?.create, () => new MemoryDirectory());
    }

    async getFileHandle(name, options) {
        return this.child(name, "file", options?.create, () => new MemoryFile());
    }

    async removeEntry(name) {
        const found = this.children.get(name);
        if (!found) {
            throw new DOMException("", "NotFoundError");
        }
        if (found.kind === "directory" && found.children.size > 0) {
            throw new DOMException("", "InvalidModificationError");
        }
        this.children.delete(name);
    }

    async *entries() {
        yield* [...this.children.entries()];
    }
}

/** @type {FileSystemDirectoryHandle | MemoryDirectory} */
let root;

// Open sync access handles by path, and the descriptors open on each.
/** @type {Map<string, {access: FileSystemSyncAccessHandle, open: number, used: number}>} */
const handles = new Map();
let tick = 0;

/** @type {Map<number, object>} */
let descriptors = new Map();
let nextDescriptor = PREOPEN + 1;

// Makes `caller` the one the calls answer.
function enter(caller) {
    preopenName = caller.preopenName;
    own = caller.own;
    memory = caller.memory;
    descriptors = caller.descriptors;
    nextDescriptor = caller.next;
}

// A guest left (it stopped): what it and those it spawned held open is let go of.
function leave({ caller, control }) {
    caller.gone = true;
    for (const port of caller.ports) port.close();
    for (const spawned of caller.guests.values()) leave(spawned);
    caller.guests.clear();
    for (const found of caller.descriptors.values()) {
        if (found.kind === "file") {
            found.held.open -= 1;
        }
    }
    caller.descriptors.clear();
    closeIdle();
    Atomics.notify(control, CONTROL.STATE);
}

function keyOf(parts) {
    return parts.join("/");
}

function view() {
    return new DataView(memory.buffer);
}

function text(pointer, length) {
    return new TextDecoder().decode(new Uint8Array(memory.buffer, pointer, length).slice());
}

function resolved(base, path) {
    const parts = [...base];
    for (const part of path.split("/")) {
        if (part === "" || part === ".") {
            continue;
        }
        if (part === "..") {
            if (parts.length > own) parts.pop();
        } else {
            parts.push(part);
        }
    }
    return parts;
}

function directoryDescriptor(fd) {
    const found = descriptors.get(fd);
    if (!found) {
        throw new Failure(EBADF);
    }
    if (found.kind !== "directory") {
        throw new Failure(ENOTDIR);
    }
    return found;
}

function pathAt(fd, pointer, length) {
    return resolved(directoryDescriptor(fd).parts, text(pointer, length));
}

async function directory(parts, create = false) {
    let at = root;
    for (const part of parts) {
        at = await at.getDirectoryHandle(part, { create });
    }
    return at;
}

// What is at a path: a directory or a file, or null when nothing is.
async function entry(parts) {
    if (parts.length === 0) {
        return root;
    }
    let parent;
    try {
        parent = await directory(parts.slice(0, -1));
    } catch (error) {
        if (errnoOf(error) === ENOENT) {
            return null;
        }
        throw error;
    }
    const name = parts[parts.length - 1];
    try {
        return await parent.getFileHandle(name);
    } catch (error) {
        if (error?.name === "NotFoundError") {
            return null;
        }
        if (error?.name !== "TypeMismatchError") {
            throw error;
        }
    }
    return await parent.getDirectoryHandle(name);
}

function closeIdle() {
    const idle = [...handles.entries()].filter(([, held]) => held.open === 0);
    if (idle.length <= IDLE_HANDLES) {
        return;
    }
    idle.sort((left, right) => left[1].used - right[1].used);
    for (const [key, held] of idle.slice(0, idle.length - IDLE_HANDLES)) {
        held.access.close();
        handles.delete(key);
    }
}

// How long opening a file another worker still holds is tried again: a guest's
// files worker ended with its instance lets go of its handles only once the
// browser has torn it down, which an instance of the same grant spawned right
// after may not wait for otherwise.
const BUSY_PATIENCE_MS = 2000;
const BUSY_RETRY_MS = 20;

async function access(parts, file) {
    const key = keyOf(parts);
    let held = handles.get(key);
    if (!held) {
        held = { access: await syncAccess(file), open: 0, used: 0 };
        handles.set(key, held);
    }
    held.used = ++tick;
    return held;
}

// A sync access handle on `file`, tried again while another worker holds it,
// up to BUSY_PATIENCE_MS.
async function syncAccess(file) {
    const until = performance.now() + BUSY_PATIENCE_MS;
    for (;;) {
        try {
            return await file.createSyncAccessHandle();
        } catch (error) {
            if (error?.name !== "NoModificationAllowedError" || performance.now() >= until) {
                throw error;
            }
            await new Promise((resolve) => setTimeout(resolve, BUSY_RETRY_MS));
        }
    }
}

// A path is about to stop naming what it names: its handle, and those of
// everything below it, are closed first, since a file with an open handle can
// be neither removed nor moved.
function release(parts) {
    const key = keyOf(parts);
    for (const [held, value] of [...handles.entries()]) {
        if (held === key || held.startsWith(key + "/")) {
            if (value.open > 0) {
                throw new Failure(EBUSY);
            }
            value.access.close();
            handles.delete(held);
        }
    }
}

function fileDescriptor(fd) {
    const found = descriptors.get(fd);
    if (!found) {
        throw new Failure(EBADF);
    }
    if (found.kind !== "file") {
        throw new Failure(EISDIR);
    }
    found.held.used = ++tick;
    return found;
}

function* iovecs(pointer, count) {
    const data = view();
    for (let index = 0; index < count; index++) {
        const at = pointer + index * 8;
        yield [data.getUint32(at, true), data.getUint32(at + 4, true)];
    }
}

function readAt(file, pointer, count, offset) {
    let total = 0;
    for (const [buffer, length] of iovecs(pointer, count)) {
        const scratch = new Uint8Array(length);
        const read = file.held.access.read(scratch, { at: offset + total });
        new Uint8Array(memory.buffer, buffer, read).set(scratch.subarray(0, read));
        total += read;
        if (read < length) {
            break;
        }
    }
    return total;
}

function writeAt(file, pointer, count, offset) {
    let total = 0;
    for (const [buffer, length] of iovecs(pointer, count)) {
        const scratch = new Uint8Array(memory.buffer, buffer, length).slice();
        total += file.held.access.write(scratch, { at: offset + total });
    }
    return total;
}

function writeFilestat(pointer, filetype, size) {
    const data = view();
    for (let at = 0; at < 64; at += 8) {
        data.setBigUint64(pointer + at, 0n, true);
    }
    data.setUint8(pointer + 16, filetype);
    data.setBigUint64(pointer + 24, 1n, true);
    data.setBigUint64(pointer + 32, BigInt(size), true);
}

const calls = {
    fd_prestat_get(fd, pointer) {
        if (fd !== PREOPEN) {
            return EBADF;
        }
        const data = view();
        data.setUint8(pointer, 0);
        data.setUint32(pointer + 4, preopenName.length, true);
        return SUCCESS;
    },

    fd_prestat_dir_name(fd, pointer, length) {
        if (fd !== PREOPEN) {
            return EBADF;
        }
        if (length < preopenName.length) {
            return EINVAL;
        }
        new Uint8Array(memory.buffer, pointer, preopenName.length).set(preopenName);
        return SUCCESS;
    },

    async path_open(fd, dirflags, path, pathLength, oflags, base, inheriting, fdflags, opened) {
        const parts = pathAt(fd, path, pathLength);
        let found = await entry(parts);
        if (found && oflags & OFLAGS_CREAT && oflags & OFLAGS_EXCL) {
            return EEXIST;
        }
        if (!found) {
            if (!(oflags & OFLAGS_CREAT) || oflags & OFLAGS_DIRECTORY || parts.length === own) {
                return ENOENT;
            }
            const parent = await directory(parts.slice(0, -1));
            found = await parent.getFileHandle(parts[parts.length - 1], { create: true });
        }
        let opening;
        if (found.kind === "directory") {
            if (oflags & OFLAGS_TRUNC) {
                return EISDIR;
            }
            opening = { kind: "directory", parts };
        } else {
            if (oflags & OFLAGS_DIRECTORY) {
                return ENOTDIR;
            }
            const held = await access(parts, found);
            if (oflags & OFLAGS_TRUNC) {
                held.access.truncate(0);
            }
            held.open += 1;
            opening = { kind: "file", parts, held, position: 0, append: (fdflags & FDFLAGS_APPEND) !== 0 };
        }
        const descriptor = nextDescriptor++;
        descriptors.set(descriptor, opening);
        view().setUint32(opened, descriptor, true);
        return SUCCESS;
    },

    fd_close(fd) {
        const found = descriptors.get(fd);
        if (!found || fd === PREOPEN) {
            return EBADF;
        }
        descriptors.delete(fd);
        if (found.kind === "file") {
            found.held.open -= 1;
            closeIdle();
        }
        return SUCCESS;
    },

    fd_read(fd, iovs, count, read) {
        const file = fileDescriptor(fd);
        const total = readAt(file, iovs, count, file.position);
        file.position += total;
        view().setUint32(read, total, true);
        return SUCCESS;
    },

    fd_pread(fd, iovs, count, offset, read) {
        const file = fileDescriptor(fd);
        view().setUint32(read, readAt(file, iovs, count, offset), true);
        return SUCCESS;
    },

    fd_write(fd, iovs, count, written) {
        const file = fileDescriptor(fd);
        if (file.append) {
            file.position = file.held.access.getSize();
        }
        const total = writeAt(file, iovs, count, file.position);
        file.position += total;
        view().setUint32(written, total, true);
        return SUCCESS;
    },

    fd_pwrite(fd, iovs, count, offset, written) {
        const file = fileDescriptor(fd);
        view().setUint32(written, writeAt(file, iovs, count, offset), true);
        return SUCCESS;
    },

    fd_seek(fd, offset, whence, position) {
        const file = fileDescriptor(fd);
        const from = [0, file.position, file.held.access.getSize()][whence];
        if (from === undefined || from + offset < 0) {
            return EINVAL;
        }
        file.position = from + offset;
        view().setBigUint64(position, BigInt(file.position), true);
        return SUCCESS;
    },

    fd_tell(fd, position) {
        view().setBigUint64(position, BigInt(fileDescriptor(fd).position), true);
        return SUCCESS;
    },

    fd_sync(fd) {
        const found = descriptors.get(fd);
        if (!found) {
            return EBADF;
        }
        if (found.kind === "file") {
            found.held.access.flush();
        }
        return SUCCESS;
    },

    fd_datasync(fd) {
        return calls.fd_sync(fd);
    },

    fd_fdstat_get(fd, pointer) {
        const found = descriptors.get(fd);
        if (!found) {
            return EBADF;
        }
        const data = view();
        data.setUint8(pointer, found.kind === "file" ? FILETYPE_REGULAR_FILE : FILETYPE_DIRECTORY);
        data.setUint16(pointer + 2, found.append ? FDFLAGS_APPEND : 0, true);
        // Every right, so that wasi-libc hands a descriptor opened under the
        // root whatever rights it asks for.
        data.setBigUint64(pointer + 8, 0xffffffffffffffffn, true);
        data.setBigUint64(pointer + 16, 0xffffffffffffffffn, true);
        return SUCCESS;
    },

    fd_fdstat_set_flags(fd, flags) {
        const found = descriptors.get(fd);
        if (!found) {
            return EBADF;
        }
        found.append = (flags & FDFLAGS_APPEND) !== 0;
        return SUCCESS;
    },

    fd_filestat_get(fd, pointer) {
        const found = descriptors.get(fd);
        if (!found) {
            return EBADF;
        }
        if (found.kind === "file") {
            writeFilestat(pointer, FILETYPE_REGULAR_FILE, found.held.access.getSize());
        } else {
            writeFilestat(pointer, FILETYPE_DIRECTORY, 0);
        }
        return SUCCESS;
    },

    fd_filestat_set_size(fd, size) {
        fileDescriptor(fd).held.access.truncate(size);
        return SUCCESS;
    },

    fd_filestat_set_times() {
        return SUCCESS;
    },

    fd_advise() {
        return SUCCESS;
    },

    fd_allocate(fd, offset, length) {
        const file = fileDescriptor(fd);
        if (file.held.access.getSize() < offset + length) {
            file.held.access.truncate(offset + length);
        }
        return SUCCESS;
    },

    async fd_readdir(fd, pointer, length, cookie, used) {
        const found = directoryDescriptor(fd);
        if (cookie === 0 || !found.listed) {
            found.listed = [];
            for await (const [name, handle] of (await directory(found.parts)).entries()) {
                found.listed.push([name, handle.kind === "directory" ? FILETYPE_DIRECTORY : FILETYPE_REGULAR_FILE]);
            }
        }
        const data = view();
        const encoder = new TextEncoder();
        let at = 0;
        for (let index = cookie; index < found.listed.length && at < length; index++) {
            const [name, filetype] = found.listed[index];
            const encoded = encoder.encode(name);
            const header = new DataView(new ArrayBuffer(24));
            header.setBigUint64(0, BigInt(index + 1), true);
            header.setBigUint64(8, BigInt(index + 1), true);
            header.setUint32(16, encoded.length, true);
            header.setUint8(20, filetype);
            const record = new Uint8Array(24 + encoded.length);
            record.set(new Uint8Array(header.buffer), 0);
            record.set(encoded, 24);
            // A record that does not fit is cut short, which tells wasi-libc to
            // ask again with a larger buffer.
            const fits = Math.min(record.length, length - at);
            new Uint8Array(memory.buffer, pointer + at, fits).set(record.subarray(0, fits));
            at += fits;
        }
        data.setUint32(used, at, true);
        return SUCCESS;
    },

    async path_filestat_get(fd, flags, path, pathLength, pointer) {
        const parts = pathAt(fd, path, pathLength);
        const found = await entry(parts);
        if (!found) {
            return ENOENT;
        }
        if (found.kind === "directory") {
            writeFilestat(pointer, FILETYPE_DIRECTORY, 0);
            return SUCCESS;
        }
        const held = handles.get(keyOf(parts));
        const size = held ? held.access.getSize() : (await found.getFile()).size;
        writeFilestat(pointer, FILETYPE_REGULAR_FILE, size);
        return SUCCESS;
    },

    path_filestat_set_times() {
        return SUCCESS;
    },

    async path_create_directory(fd, path, pathLength) {
        const parts = pathAt(fd, path, pathLength);
        if (parts.length === own || (await entry(parts))) {
            return EEXIST;
        }
        await (await directory(parts.slice(0, -1))).getDirectoryHandle(parts[parts.length - 1], {
            create: true,
        });
        return SUCCESS;
    },

    async path_remove_directory(fd, path, pathLength) {
        const parts = pathAt(fd, path, pathLength);
        const found = await entry(parts);
        if (!found) {
            return ENOENT;
        }
        if (found.kind !== "directory" || parts.length === own) {
            return ENOTDIR;
        }
        await (await directory(parts.slice(0, -1))).removeEntry(parts[parts.length - 1]);
        return SUCCESS;
    },

    async path_unlink_file(fd, path, pathLength) {
        const parts = pathAt(fd, path, pathLength);
        const found = await entry(parts);
        if (!found) {
            return ENOENT;
        }
        if (found.kind !== "file") {
            return EISDIR;
        }
        release(parts);
        await (await directory(parts.slice(0, -1))).removeEntry(parts[parts.length - 1]);
        return SUCCESS;
    },

    async path_rename(fd, path, pathLength, toFd, toPath, toPathLength) {
        const from = pathAt(fd, path, pathLength);
        const to = pathAt(toFd, toPath, toPathLength);
        if (from.length === own || to.length === own) {
            return EBUSY;
        }
        const found = await entry(from);
        if (!found) {
            return ENOENT;
        }
        if (keyOf(from) === keyOf(to)) {
            return SUCCESS;
        }
        if (found.kind !== "file") {
            // Nothing the host does renames a directory.
            return ENOTSUP;
        }
        const replaced = await entry(to);
        if (replaced?.kind === "directory") {
            return EISDIR;
        }
        release(from);
        const target = await directory(to.slice(0, -1));
        const name = to[to.length - 1];
        if (replaced) {
            release(to);
            await target.removeEntry(name);
        }
        if (typeof found.move === "function") {
            await found.move(target, name);
            return SUCCESS;
        }
        const source = await found.createSyncAccessHandle();
        const copy = await (await target.getFileHandle(name, { create: true })).createSyncAccessHandle();
        try {
            const bytes = new Uint8Array(source.getSize());
            source.read(bytes, { at: 0 });
            copy.truncate(0);
            copy.write(bytes, { at: 0 });
            copy.flush();
        } finally {
            source.close();
            copy.close();
        }
        await (await directory(from.slice(0, -1))).removeEntry(from[from.length - 1]);
        return SUCCESS;
    },

    path_readlink() {
        return EINVAL;
    },

    path_symlink() {
        return ENOTSUP;
    },

    path_link() {
        return ENOTSUP;
    },
};

for (const name of FILE_CALLS) {
    if (!(name in calls)) {
        throw new Error(`files.js does not answer ${name}, which wasi.js forwards`);
    }
}


async function answer(caller, control, args) {
    await caller.ready;
    const name = FILE_CALLS[control[CONTROL.CALL]];
    const count = calls[name].length;
    const values = [];
    for (let index = 0; index < count; index++) {
        values.push(Number(args[index]));
    }
    const answered = turn.then(async () => {
        // One that left asks nothing more of what it let go of.
        if (caller.gone) {
            return EBADF;
        }
        enter(caller);
        try {
            return await calls[name](...values);
        } catch (error) {
            return errnoOf(error);
        } finally {
            caller.next = nextDescriptor;
        }
    });
    turn = answered;
    return await answered;
}

// How long a caller's loop waits on its channel at once where the browser has
// no Atomics.waitAsync, before it lets the other callers' loops run.
const WAIT_SLICE_MS = 5;

async function serve(caller, control, args) {
    while (!caller.gone) {
        const state = Atomics.load(control, CONTROL.STATE);
        if (state !== CONTROL.ASKED) {
            // forward() notifies STATE once it stores ASKED, as `leave` does.
            if (typeof Atomics.waitAsync === "function") {
                const waiting = Atomics.waitAsync(control, CONTROL.STATE, state);
                if (waiting.async) {
                    await waiting.value;
                }
            } else if (Atomics.wait(control, CONTROL.STATE, state, WAIT_SLICE_MS) === "timed-out") {
                await new Promise((resolve) => setTimeout(resolve, 0));
            }
            continue;
        }
        control[CONTROL.RESULT] = await answer(caller, control, args);
        Atomics.store(control, CONTROL.STATE, CONTROL.ANSWERED);
        Atomics.notify(control, CONTROL.STATE);
    }
}

async function openRoot() {
    let opfs;
    try {
        opfs = await navigator.storage.getDirectory();
        // The probe a private window fails: it can list the directory but
        // cannot open a file in it for synchronous access. Each worker probes
        // a file of its own, so two starting at once do not find each other's
        // busy.
        const name = `.probe-${crypto.randomUUID()}`;
        const probe = await opfs.getFileHandle(name, { create: true });
        (await probe.createSyncAccessHandle()).close();
        await opfs.removeEntry(name).catch(() => {});
        return { root: opfs, persistent: true };
    } catch (error) {
        console.warn("the origin private file system is unavailable, so nothing is saved", error);
        return { root: new MemoryDirectory(), persistent: false };
    }
}

function split(path) {
    return path.split("/").filter((part) => part !== "");
}

// Opens the root at `parts` of the origin private file system, made if need be.
async function openDirectory(parts) {
    const opened = await openRoot();
    root = opened.root;
    root = await directory(parts, true);
    return opened.persistent;
}

// be-host's own worker's caller: the page hands this worker its channel and,
// later, its memory, which may arrive while the directory still opens.
let host = null;
const hostCaller = () => (host ??= new Caller("/"));
// Whether `root` was opened, or why it could not be, once the first message said
// which directory, and its parts.
let opening = null;
let rootParts = [];

// be-host's page hands this worker the channel it made (`control` and `args`) and
// its memory.
async function serveHost({ control, args }) {
    opening ??= openDirectory(rootParts);
    const persistent = await opening;
    self.postMessage({ ready: true, persistent });
    serve(hostCaller(), new Int32Array(control), new BigInt64Array(args));
}

// Whoever starts guests, the page or, for those it spawned, a guest, asks for them by the ids
// it names them by among its `guests`: to answer one's calls (`port`), to answer those of the
// guests it spawns, which its worker asks for through `nest`, or to let go of one (`leave`).
async function serveGuests(guests, { port, nest, leave: left, guest, directory: path, preopen }) {
    if (left !== undefined) {
        const found = guests.get(left);
        guests.delete(left);
        if (found) {
            await turn;
            leave(found);
        }
        return;
    }
    if (nest) {
        const caller = guests.get(guest)?.caller;
        if (!caller) {
            nest.close();
            return;
        }
        caller.ports.push(nest);
        nest.onmessage = (event) => serveGuests(caller.guests, event.data);
        return;
    }
    // The first names the directory this worker's root is; every other names it, or one inside
    // it. `port` reaches the guest's worker, which the channel made here goes through, with the
    // window that stands in for the guest's memory: only once the directory is open, or the
    // reason it cannot be, which fails the guest's start rather than leave its first file call
    // waiting for a worker that never serves it.
    if (opening === null) {
        rootParts = split(path);
        opening = openDirectory(rootParts);
    }
    const parts = split(path).slice(rootParts.length);
    const caller = new Caller(preopen, parts);
    const control = new Int32Array(new SharedArrayBuffer(CONTROL.WORDS * 4));
    const args = new BigInt64Array(new SharedArrayBuffer(CONTROL.ARGUMENTS * 8));
    guests.set(guest, { caller, control });
    try {
        await opening;
        await directory(parts, true);
    } catch (error) {
        port.postMessage({ error: `the directory ${path} could not be opened: ${error?.message ?? error}` });
        port.close();
        return;
    }
    const window = new SharedArrayBuffer(WINDOW);
    // The guest's worker closes the port once it has this: Firefox delivers no shared memory over a
    // port its sender closed right after.
    port.postMessage({ control: control.buffer, args: args.buffer, window });
    caller.bind({ buffer: window });
    serve(caller, control, args);
}

self.onmessage = async (event) => {
    if (event.data.memory) {
        hostCaller().bind(event.data.memory);
    } else if (event.data.control) {
        await serveHost(event.data);
    } else {
        await serveGuests(guests, event.data);
    }
};
