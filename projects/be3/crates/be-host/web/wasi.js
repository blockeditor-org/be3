// The wasi_snapshot_preview1 calls the module makes.
//
// be-host is built for wasm32-wasip1-threads, so Rust's standard library and
// any C linked into it reach the host through WASI. wasm-bindgen
// emits those as imports from the bare specifier "wasi_snapshot_preview1",
// which index.html points at this file with an import map.
//
// A browser is not a WASI host: there is no environment and no process to
// exit. Only the calls the module actually makes are implemented, and the rest
// report that they are unsupported rather than pretending to succeed, so a
// wrong assumption surfaces as a clear error instead of silently corrupting
// state.
//
// The file system is the host's only: once the host's worker binds files.js's
// channel (bindFiles), every call on a descriptor other than the standard
// streams is forwarded to that worker, which answers it from the origin private
// file system, and the caller waits for the answer with Atomics.wait. Only a
// worker binds one: be-host's page refuses every file call loudly (refuseFiles),
// since it may not wait. An app binds no channel and has no file system at all.
//
// The memory may be shared (be-host's own; an app's never is), and then it is a
// SharedArrayBuffer. TextDecoder and getRandomValues both refuse to look at
// one, and every call that reads or writes bytes copies through an unshared
// buffer for that reason.

/** @type {WebAssembly.Memory | null} */
let memory = null;

// The calls files.js answers, by their index in FILE_CALLS, and what each of
// their arguments is, which a guest's call is marshalled by (guestForward):
// "v" a value, as it is; "in" a pointer to bytes the call reads, and "out" one
// to bytes it writes, each as long as the "len" after it; a number, a pointer
// to that many bytes the call writes; "read" and "write" the iovecs the call
// fills or writes from, as many as the "len" after them; "at" the offset a
// positioned read or write starts at.
export const FILE_ARGUMENTS = {
    fd_prestat_get: ["v", 8],
    fd_prestat_dir_name: ["v", "out", "len"],
    path_open: ["v", "v", "in", "len", "v", "v", "v", "v", 4],
    fd_close: ["v"],
    fd_read: ["v", "read", "len", 4],
    fd_pread: ["v", "read", "len", "at", 4],
    fd_write: ["v", "write", "len", 4],
    fd_pwrite: ["v", "write", "len", "at", 4],
    fd_seek: ["v", "v", "v", 8],
    fd_tell: ["v", 8],
    fd_sync: ["v"],
    fd_datasync: ["v"],
    fd_fdstat_get: ["v", 24],
    fd_fdstat_set_flags: ["v", "v"],
    fd_filestat_get: ["v", 64],
    fd_filestat_set_size: ["v", "v"],
    fd_filestat_set_times: ["v", "v", "v", "v"],
    fd_advise: ["v", "v", "v", "v"],
    fd_allocate: ["v", "v", "v"],
    fd_readdir: ["v", "out", "len", "v", 4],
    path_filestat_get: ["v", "v", "in", "len", 64],
    path_filestat_set_times: ["v", "v", "in", "len", "v", "v", "v"],
    path_create_directory: ["v", "in", "len"],
    path_remove_directory: ["v", "in", "len"],
    path_unlink_file: ["v", "in", "len"],
    path_rename: ["v", "in", "len", "v", "in", "len"],
    path_readlink: ["v", "in", "len", "out", "len", 4],
    path_symlink: ["in", "len", "v", "in", "len"],
    path_link: ["v", "v", "in", "len", "v", "in", "len"],
};

export const FILE_CALLS = Object.keys(FILE_ARGUMENTS);

// The bytes of a guest's window (guestForward): what one call reads and writes
// beside its data, and as much of its data as fits. A read or write of more
// is split into calls of what fits.
export const WINDOW = 256 * 1024;

// The channel's control words: a lock between callers, the state of the one
// call in flight, which call it is, and its errno. Its arguments are a
// BigInt64Array beside it.
export const CONTROL = { LOCK: 0, STATE: 1, CALL: 2, RESULT: 3, IDLE: 0, ASKED: 1, ANSWERED: 2, WORDS: 4, ARGUMENTS: 10 };

/** @type {{control: Int32Array, args: BigInt64Array, window: Uint8Array | null} | null} */
let files = null;

// Set on be-host's page, which makes no file call: each one fails, saying so (refuseFiles).
let refusing = false;

/**
 * Has every file call fail, naming itself on the console, rather than answer as if there were
 * no files: be-host's page binds no channel, since its host's worker makes the file calls
 * (projects/be3/decisions/the_web_page_never_waits.md), so a call on the page is a bug worth hearing about.
 */
export function refuseFiles() {
    refusing = true;
}

const canBlock = typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope;

/**
 * Hands the shim the channel to files.js: two SharedArrayBuffers, the
 * control words and the arguments, which a thread is handed too, and for a
 * guest, whose memory files.js cannot reach, a third, the window its calls
 * are marshalled through (guestForward), which files.js makes and sends the
 * guest through the port it was handed.
 */
export function bindFiles(channel) {
    files = channel && {
        channel,
        control: new Int32Array(channel.control),
        args: new BigInt64Array(channel.args),
        window: channel.window ? new Uint8Array(channel.window) : null,
    };
}

/** The channel bindFiles was given, to hand on to a thread. */
export function filesChannel() {
    return files?.channel ?? null;
}

// Only a worker forwards a file call, so this waits for real: a page binds no channel, and
// Atomics.wait would throw on one rather than spin.
function waitWhile(control, index, value) {
    while (Atomics.load(control, index) === value) {
        Atomics.wait(control, index, value);
    }
}

function forward(name, values) {
    const { control, args } = files;
    while (Atomics.compareExchange(control, CONTROL.LOCK, 0, 1) !== 0) {
        waitWhile(control, CONTROL.LOCK, 1);
    }
    try {
        values.forEach((value, index) => {
            // A 32-bit argument is a pointer, a length, a descriptor or
            // flags, all unsigned; a 64-bit one arrives as a BigInt.
            args[index] = typeof value === "bigint" ? value : BigInt(value >>> 0);
        });
        control[CONTROL.CALL] = FILE_CALLS.indexOf(name);
        Atomics.store(control, CONTROL.STATE, CONTROL.ASKED);
        Atomics.notify(control, CONTROL.STATE);
        waitWhile(control, CONTROL.STATE, CONTROL.ASKED);
        const result = control[CONTROL.RESULT];
        Atomics.store(control, CONTROL.STATE, CONTROL.IDLE);
        return result;
    } finally {
        Atomics.store(control, CONTROL.LOCK, 0);
        Atomics.notify(control, CONTROL.LOCK, 1);
    }
}

// A guest's call, whose memory files.js cannot reach: what it reads is copied
// into the window, its pointers are made the window's, and what it wrote is
// copied back. A read or write longer than fits is split into calls of what
// does, until one moves less than it was asked to; a positioned one moves on
// its offset with each.
function guestForward(name, values) {
    const window = files.window;
    const spec = FILE_ARGUMENTS[name];
    const sent = [...values];
    const outs = [];
    let data = null;
    let used = 0;
    const take = (length, errno) => {
        const at = Math.ceil(used / 8) * 8;
        if (at + length > window.length) throw errno;
        used = at + length;
        return at;
    };
    try {
        spec.forEach((kind, index) => {
            // Read only where the spec says they are: a 64-bit argument arrives as a BigInt.
            if (kind === "v" || kind === "len" || kind === "at") return;
            const pointer = values[index] >>> 0;
            const length = kind === "in" || kind === "out" ? values[index + 1] >>> 0 : 0;
            if (kind === "in") {
                sent[index] = take(length, ENAMETOOLONG);
                window.set(bytes(pointer, length), sent[index]);
            } else if (kind === "out" || typeof kind === "number") {
                const size = kind === "out" ? length : kind;
                sent[index] = take(size, ENOBUFS);
                outs.push([pointer, sent[index], size]);
            } else if (kind === "read" || kind === "write") {
                data = { index, writes: kind === "write", at: spec.indexOf("at") };
            }
        });
        if (data === null) {
            const result = forward(name, sent);
            if (result === SUCCESS) {
                for (const [pointer, at, size] of outs) bytes(pointer, size).set(window.subarray(at, at + size));
            }
            return result;
        }
        return guestData(name, values, sent, data, outs.pop(), take);
    } catch (errno) {
        if (typeof errno !== "number") throw errno;
        return errno;
    }
}

// The iovecs a guest's read or write names, as [pointer, length] pairs.
function iovecs(pointer, count) {
    const data = view();
    return Array.from({ length: count }, (_, index) => [
        data.getUint32(pointer + index * 8, true),
        data.getUint32(pointer + index * 8 + 4, true),
    ]);
}

// Calls `each(pointer, from, length)` for the pieces of `segments` that the
// bytes [from, from + length) of their concatenation lie in, `from` counted
// from the range's start.
function pieces(segments, from, length, each) {
    let start = 0;
    for (const [pointer, size] of segments) {
        const low = Math.max(start, from);
        const high = Math.min(start + size, from + length);
        if (low < high) each(pointer + (low - start), low - from, high - low);
        start += size;
    }
}

function guestData(name, values, sent, data, [moved, movedAt], take) {
    const window = files.window;
    const shared = new DataView(window.buffer);
    const segments = iovecs(values[data.index] >>> 0, values[data.index + 1] >>> 0);
    const total = segments.reduce((sum, [, size]) => sum + size, 0);
    const iovec = take(8, ENOBUFS);
    const chunkAt = take(0, ENOBUFS);
    const room = window.length - chunkAt;
    if (room === 0) return ENOBUFS;
    let done = 0;
    for (;;) {
        const chunk = Math.min(room, total - done);
        if (data.writes) {
            pieces(segments, done, chunk, (pointer, at, length) =>
                window.set(bytes(pointer, length), chunkAt + at),
            );
        }
        shared.setUint32(iovec, chunkAt, true);
        shared.setUint32(iovec + 4, chunk, true);
        sent[data.index] = iovec;
        sent[data.index + 1] = 1;
        if (data.at >= 0) sent[data.at] = BigInt(values[data.at]) + BigInt(done);
        const result = forward(name, sent);
        if (result !== SUCCESS) {
            if (done === 0) return result;
            break;
        }
        const count = shared.getUint32(movedAt, true);
        if (!data.writes) {
            pieces(segments, done, count, (pointer, at, length) =>
                bytes(pointer, length).set(window.subarray(chunkAt + at, chunkAt + at + length)),
            );
        }
        done += count;
        if (count < chunk || done >= total) break;
    }
    view().setUint32(moved, done, true);
    return SUCCESS;
}

function isStream(fd) {
    return fd === 0 || fd === STDOUT || fd === STDERR;
}

/**
 * Hands the shim the module's memory. The wasm-bindgen glue runs the module's
 * start function during initialisation, before it returns the exports, so this
 * cannot be called any earlier than immediately after `init()` resolves.
 */
export function bindMemory(exported) {
    memory = exported;
}

// WASI errno values.
const SUCCESS = 0;
const EBADF = 8;
const EINVAL = 28;
const ENAMETOOLONG = 37;
const ENOBUFS = 42;
const ENOENT = 44;
const ENOTSUP = 58;

// WASI filetype values.
const FILETYPE_CHARACTER_DEVICE = 2;

const STDOUT = 1;
const STDERR = 2;

function view() {
    if (memory === null) {
        throw new Error(
            "a WASI call was made before the module's memory was bound; " +
                "bindMemory must be called as soon as init() resolves",
        );
    }
    return new DataView(memory.buffer);
}

function bytes(pointer, length) {
    if (memory === null) {
        throw new Error("a WASI call was made before the module's memory was bound");
    }
    return new Uint8Array(memory.buffer, pointer, length);
}

function copied(pointer, length) {
    return bytes(pointer, length).slice();
}

// Text written to a stream is buffered until a newline, so a line logged in
// pieces arrives in the console as one message.
const pending = new Map();
const decoder = new TextDecoder();

function writeStream(fd, text) {
    const buffered = (pending.get(fd) ?? "") + text;
    const lines = buffered.split("\n");
    pending.set(fd, lines.pop() ?? "");
    for (const line of lines) {
        if (fd === STDERR) {
            console.error(line);
        } else {
            console.log(line);
        }
    }
}

function stream_fd_write(fd, iovsPointer, iovsLength, writtenPointer) {
    if (fd !== STDOUT && fd !== STDERR) {
        return EBADF;
    }
    const data = view();
    let written = 0;
    let text = "";
    for (let index = 0; index < iovsLength; index++) {
        const entry = iovsPointer + index * 8;
        const bufferPointer = data.getUint32(entry, true);
        const bufferLength = data.getUint32(entry + 4, true);
        text += decoder.decode(copied(bufferPointer, bufferLength));
        written += bufferLength;
    }
    writeStream(fd, text);
    view().setUint32(writtenPointer, written, true);
    return SUCCESS;
}

function stream_fd_read(fd, iovsPointer, iovsLength, readPointer) {
    // Nothing can be read: report end of file rather than an error, which is
    // what a closed stdin looks like.
    view().setUint32(readPointer, 0, true);
    return SUCCESS;
}

function stream_fd_close() {
    return SUCCESS;
}

function stream_fd_seek() {
    // The standard streams are not seekable.
    return ENOTSUP;
}

function stream_fd_fdstat_get(fd, resultPointer) {
    if (fd !== STDOUT && fd !== STDERR && fd !== 0) {
        return EBADF;
    }
    // fdstat is { filetype: u8, flags: u16 at offset 2, rights: u64 at 8,
    // rights_inheriting: u64 at 16 }. Reporting a character device keeps the
    // standard library from treating stdout as a seekable file.
    const data = view();
    data.setUint8(resultPointer, FILETYPE_CHARACTER_DEVICE);
    data.setUint16(resultPointer + 2, 0, true);
    data.setBigUint64(resultPointer + 8, 0n, true);
    data.setBigUint64(resultPointer + 16, 0n, true);
    return SUCCESS;
}

function stream_fd_fdstat_set_flags() {
    return SUCCESS;
}

function none_fd_filestat_get() {
    return EBADF;
}

function none_fd_prestat_get() {
    // No preopened directories. Reporting EBADF ends the standard library's
    // scan for them, which is what leaves the module with no filesystem.
    return EBADF;
}

function none_fd_prestat_dir_name() {
    return EBADF;
}

function none_path_open() {
    // There is no filesystem, so every path is missing. The host only reaches
    // here through code paths that already tolerate a failed open, such as the
    // text editor's search for system fonts, which the web build answers with
    // fonts held in the binary instead.
    return ENOENT;
}

// The rest of the filesystem calls, which C linked into an app (PDFium's
// search for system fonts, which the app turns off) imports whether or not
// it reaches them. With no directories there is nothing to list, stat or remove.

function none_fd_readdir() {
    return EBADF;
}

function none_path_filestat_get() {
    return ENOENT;
}

function none_path_remove_directory() {
    return ENOENT;
}

function none_path_unlink_file() {
    return ENOENT;
}

export function environ_sizes_get(countPointer, sizePointer) {
    const data = view();
    data.setUint32(countPointer, 0, true);
    data.setUint32(sizePointer, 0, true);
    return SUCCESS;
}

export function environ_get() {
    // Nothing to write: the environment is empty.
    return SUCCESS;
}

// The furthest the monotonic clock read, which it never reads behind, and how
// far ahead of the page's clock it runs once a held clock is let go: as far as
// it was held ahead, so it runs on from there rather than standing still.
let monotonicRead = 0;
let monotonicOffset = 0;
let wasHeld = false;

export function clock_time_get(clockId, precision, resultPointer) {
    // Clock ids: 0 realtime, 1 monotonic. Both are reported in nanoseconds.
    // The monotonic clock counts from the page's time origin in every worker
    // too, so an Instant one context makes means the same time in another.
    // In the worker of an instance granted timers it is where the page holds
    // its frame clock while it is stopped (be-wasm-guest-host's guest.js).
    const held = globalThis.be3HeldClock;
    let milliseconds = Date.now();
    if (clockId !== 0) {
        const real = performance.timeOrigin + performance.now();
        if (wasHeld && held == null) {
            monotonicOffset = Math.max(monotonicOffset, monotonicRead - real);
        }
        wasHeld = held != null;
        monotonicRead = Math.max(monotonicRead, held ?? real + monotonicOffset);
        milliseconds = monotonicRead;
    }
    view().setBigUint64(resultPointer, BigInt(Math.round(milliseconds * 1e6)), true);
    return SUCCESS;
}

export function random_get(pointer, length) {
    const filled = new Uint8Array(length);
    crypto.getRandomValues(filled);
    bytes(pointer, length).set(filled);
    return SUCCESS;
}

export function sched_yield() {
    // A thread cannot hand the rest of its slice to another one from inside
    // WebAssembly, and the caller only needs the call to not fail.
    return SUCCESS;
}

export function proc_exit(code) {
    throw new Error(`be-host exited with status ${code}`);
}


// A file call: the standard streams are answered here, anything else by
// files.js when the page bound it, and as if there were no files when not.
function file(name, stream, none) {
    return (...values) => {
        if (stream && isStream(values[0])) {
            return stream(...values);
        }
        if (files !== null) {
            return files.window ? guestForward(name, values) : forward(name, values);
        }
        if (refusing) {
            console.error(
                `be-host: the page made a file call, ${name}, which only the host's worker makes (projects/be3/decisions/the_web_page_never_waits.md)`,
            );
            return name.startsWith("fd_") ? EBADF : ENOENT;
        }
        if (none) {
            return none(...values);
        }
        return name.startsWith("fd_") ? EBADF : ENOENT;
    };
}

export const fd_prestat_get = file("fd_prestat_get", null, none_fd_prestat_get);
export const fd_prestat_dir_name = file("fd_prestat_dir_name", null, none_fd_prestat_dir_name);
export const path_open = file("path_open", null, none_path_open);
export const fd_close = file("fd_close", stream_fd_close, null);
export const fd_read = file("fd_read", stream_fd_read, null);
export const fd_pread = file("fd_pread", null, null);
export const fd_write = file("fd_write", stream_fd_write, null);
export const fd_pwrite = file("fd_pwrite", null, null);
export const fd_seek = file("fd_seek", stream_fd_seek, null);
export const fd_tell = file("fd_tell", null, null);
export const fd_sync = file("fd_sync", null, null);
export const fd_datasync = file("fd_datasync", null, null);
export const fd_fdstat_get = file("fd_fdstat_get", stream_fd_fdstat_get, null);
export const fd_fdstat_set_flags = file("fd_fdstat_set_flags", stream_fd_fdstat_set_flags, null);
export const fd_filestat_get = file("fd_filestat_get", null, none_fd_filestat_get);
export const fd_filestat_set_size = file("fd_filestat_set_size", null, null);
export const fd_filestat_set_times = file("fd_filestat_set_times", null, null);
export const fd_advise = file("fd_advise", null, null);
export const fd_allocate = file("fd_allocate", null, null);
export const fd_readdir = file("fd_readdir", null, none_fd_readdir);
export const path_filestat_get = file("path_filestat_get", null, none_path_filestat_get);
export const path_filestat_set_times = file("path_filestat_set_times", null, null);
export const path_create_directory = file("path_create_directory", null, null);
export const path_remove_directory = file("path_remove_directory", null, none_path_remove_directory);
export const path_unlink_file = file("path_unlink_file", null, none_path_unlink_file);
export const path_rename = file("path_rename", null, null);
export const path_readlink = file("path_readlink", null, null);
export const path_symlink = file("path_symlink", null, null);
export const path_link = file("path_link", null, null);

export function poll_oneoff(subscriptions, events, count, written) {
    // Only a clock is waited on: the longest wait asked for is slept in a
    // worker, and every subscription is then reported as having fired. The
    // page cannot sleep and returns at once.
    const data = view();
    let longest = 0n;
    for (let index = 0; index < count; index++) {
        const at = subscriptions + index * 48;
        if (data.getUint8(at + 8) === 0) {
            const timeout = data.getBigUint64(at + 24, true);
            longest = timeout > longest ? timeout : longest;
        }
    }
    if (canBlock && longest > 0n) {
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, Number(longest / 1000000n));
    }
    for (let index = 0; index < count; index++) {
        const from = subscriptions + index * 48;
        const at = events + index * 32;
        data.setBigUint64(at, data.getBigUint64(from, true), true);
        data.setUint16(at + 8, SUCCESS, true);
        data.setUint8(at + 10, data.getUint8(from + 8));
        data.setBigUint64(at + 16, 0n, true);
        data.setUint16(at + 24, 0, true);
    }
    data.setUint32(written, count, true);
    return SUCCESS;
}
