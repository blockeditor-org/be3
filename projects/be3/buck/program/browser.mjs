// What the browser drivers here share (page-test.mjs, web-test.mjs and web-host-test.mjs): Chromium
// through Playwright, and a static server for a directory.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, normalize } from "node:path";

const TYPES = {
    ".html": "text/html",
    ".js": "text/javascript",
    ".mjs": "text/javascript",
    ".json": "application/json",
    ".wasm": "application/wasm",
    ".ttf": "font/ttf",
    ".woff2": "font/woff2",
    ".css": "text/css",
};

// Playwright's `chromium`: from NODE_PATH, which names projects/monorepo/buck/tools:playwright-modules on a worker,
// else from npm's global modules.
function playwright() {
    const require = createRequire(import.meta.url);
    const places = [undefined];
    try {
        places.push(execFileSync("npm", ["root", "-g"], { encoding: "utf8" }).trim());
    } catch {}
    for (const place of places) {
        try {
            return require(place ? join(place, "playwright") : "playwright").chromium;
        } catch {}
    }
    console.error(
        "Playwright is missing: NODE_PATH names it on a worker, or install it with `npm install -g playwright`. The browser tests fail without it.",
    );
    process.exit(1);
}

// Chromium, BE3_CHROME when set, else Playwright's own, with `args` added to running as root
// with no sandbox. Its singleton socket lives in TMPDIR, and buck's is too long a path for a Unix
// socket, so `temporary` is a short directory for it. It exits rather than skipping when there is
// no browser.
export async function launch({ args = [], temporary }) {
    const chromium = playwright();
    const executablePath = process.env.BE3_CHROME || chromium.executablePath();
    if (!executablePath || !existsSync(executablePath)) {
        console.error(
            `No browser: ${executablePath || "Playwright names no Chromium"} is not there. Set BE3_CHROME to a Chrome or Chromium, or run \`npx playwright install chromium\`.`,
        );
        process.exit(1);
    }
    return await chromium.launch({
        executablePath,
        args: ["--no-sandbox", "--disable-dev-shm-usage", ...args],
        env: { ...process.env, TMPDIR: temporary },
    });
}

// Serves `directory` on a free port of 127.0.0.1, `/` as its index.html, cross-origin isolated
// (the bundles' threads need SharedArrayBuffer) and never cached, and a WebSocket at `/echo`
// that sends back each binary message it hears (a page test's network; echo), with how many such
// sockets opened and closed so far at `/echo-sockets`, as JSON { opened, closed }. A request to
// `/silent` is never answered, and `/silent-requests` says how many such requests came and how
// many of their connections closed, as JSON { opened, closed }. `/served` says how often each file
// was asked for so far, as JSON by its path. It answers { origin, close }, the
// origin without its trailing slash.
export async function serve(directory) {
    const sockets = { opened: 0, closed: 0 };
    const silent = { opened: 0, closed: 0 };
    const served = {};
    const held = [];
    let reach = "half";
    let unplugged = false;
    let front = "index.html";
    const stalled = new Map();
    let flowing = Promise.withResolvers();
    const server = createServer(async (request, response) => {
        const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
        if (path === "/echo-sockets") {
            response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
            response.end(JSON.stringify(sockets));
            return;
        }
        if (path === "/silent-requests") {
            response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
            response.end(JSON.stringify(silent));
            return;
        }
        if (path === "/served") {
            response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
            response.end(JSON.stringify(served));
            return;
        }
        if (path === "/silent") {
            silent.opened += 1;
            response.on("close", () => (silent.closed += 1));
            return;
        }
        // `/app/held` sends the first half of its file and no more, until `/cut` drops its connection. From
        // then on it is cut there at once, until `/uncut`, after which it is whole.
        if (path === "/app/held") {
            response.writeHead(200, { "Content-Type": "application/wasm", "Content-Length": 8, "Cache-Control": "no-store" });
            if (reach === "whole") return void response.end("\0asm\x01\0\0\0");
            response.write("\0asm", () => reach === "cut" && response.destroy());
            held.push(response);
            return;
        }
        if (path === "/cut" || path === "/uncut") {
            reach = path === "/cut" ? "cut" : "whole";
            for (const partial of held.splice(0)) partial.destroy();
            response.writeHead(204).end();
            return;
        }
        // Nothing is answered from `/unplug` until `/plug`.
        if (path === "/unplug" || path === "/plug") {
            unplugged = path === "/unplug";
            response.writeHead(204).end();
            return;
        }
        if (unplugged) {
            response.destroy();
            return;
        }
        // `/front/FILE` has `/app/` answer with that file, as a deploy does. `/stall/PATH` holds the
        // requests for PATH until `/flow`; `/stalled/PATH` answers once one is held.
        if (path.startsWith("/front/")) {
            front = path.slice("/front/".length);
            response.writeHead(204).end();
            return;
        }
        if (path.startsWith("/stall/")) {
            stalled.set(path.slice("/stall".length), Promise.withResolvers());
            response.writeHead(204).end();
            return;
        }
        if (path.startsWith("/stalled/")) {
            await stalled.get(path.slice("/stalled".length)).promise;
            response.writeHead(204).end();
            return;
        }
        if (path === "/flow") {
            flowing.resolve();
            flowing = Promise.withResolvers();
            stalled.clear();
            response.writeHead(204).end();
            return;
        }
        if (stalled.has(path)) {
            stalled.get(path).resolve();
            await flowing.promise;
        }
        const file = join(directory, path === "/" ? "index.html" : path === "/app/" ? front : path);
        if (!file.startsWith(directory)) {
            response.writeHead(403).end();
            return;
        }
        served[path] = (served[path] ?? 0) + 1;
        try {
            const body = await readFile(file);
            response.writeHead(200, {
                "Content-Type": TYPES[extname(file)] ?? "application/octet-stream",
                "Cross-Origin-Opener-Policy": "same-origin",
                "Cross-Origin-Embedder-Policy": "require-corp",
                "Cache-Control": "no-store",
            });
            response.end(body);
        } catch {
            response.writeHead(404).end();
        }
    });
    server.on("upgrade", (request, socket) => {
        if (new URL(request.url, "http://localhost").pathname !== "/echo") {
            socket.destroy();
            return;
        }
        sockets.opened += 1;
        socket.on("close", () => (sockets.closed += 1));
        echo(request, socket);
    });
    await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
    return { origin: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

// A WebSocket (RFC 6455) that sends back each binary message the browser sends it, unfragmented,
// and closes when the browser does.
function echo(request, socket) {
    const accept = createHash("sha1")
        .update(`${request.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
        .digest("base64");
    socket.write(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" +
            `Sec-WebSocket-Accept: ${accept}\r\n\r\n`,
    );
    let buffered = Buffer.alloc(0);
    socket.on("data", (data) => {
        buffered = Buffer.concat([buffered, data]);
        for (;;) {
            if (buffered.length < 2) return;
            const opcode = buffered[0] & 0x0f;
            let length = buffered[1] & 0x7f;
            let at = 2;
            if (length === 126) {
                if (buffered.length < 4) return;
                length = buffered.readUInt16BE(2);
                at = 4;
            } else if (length === 127) {
                if (buffered.length < 10) return;
                length = Number(buffered.readBigUInt64BE(2));
                at = 10;
            }
            // What the browser sends is always masked.
            if (buffered.length < at + 4 + length) return;
            const mask = buffered.subarray(at, at + 4);
            const payload = Buffer.from(buffered.subarray(at + 4, at + 4 + length));
            for (let i = 0; i < payload.length; i++) payload[i] ^= mask[i % 4];
            buffered = buffered.subarray(at + 4 + length);
            if (opcode === 0x8) {
                socket.end(Buffer.from([0x88, 0]));
                return;
            }
            if (opcode === 0x2) socket.write(Buffer.concat([frameHeader(payload.length), payload]));
        }
    });
    socket.on("error", () => socket.destroy());
}

// An unmasked final binary frame's header for a payload of `length` bytes.
function frameHeader(length) {
    if (length < 126) return Buffer.from([0x82, length]);
    if (length < 65536) {
        const header = Buffer.from([0x82, 126, 0, 0]);
        header.writeUInt16BE(length, 2);
        return header;
    }
    const header = Buffer.alloc(10);
    header[0] = 0x82;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(length), 2);
    return header;
}
