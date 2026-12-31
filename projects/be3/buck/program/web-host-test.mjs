// Runs a test of the whole web host (web_host_test in drive.bzl) in Chromium through
// Playwright:
//
//   node web-host-test.mjs --bundle=DIR --server=BIN --caddy=DIR --caddyfile=FILE TEST.mjs
//
// It starts be-server and Caddy in front of the bundle in a directory of its own, as web-dev.sh
// does, opens the page in Chromium with `?dev-workspace&automation`, whose root (be-root) has its
// block stack's instance sign in as dev@localhost through the portal (web-sign-in.mjs), waits for the
// workspace, and calls TEST.mjs's default export with a `test` object, which is Dev's account
// (below) with:
//
//   await test.account(name, apart)   another account, `name` (its address is name@localhost),
//                               signed in on a page of its own browser context, so of its own
//                               storage; with `apart`, an address the test serves the server at
//                               too, on a page whose build names that server, as a deployed one's
//   test.serverLog             the server's log file
//   await test.endpoints()      the push endpoints the server holds, [{ account, address }]
//   await test.until(check, what)   check()'s first truthy answer, asked again until one comes:
//                               for state nothing announces, such as the server's database
//
// An account is { name, page, context, drive, openPage, deliverPush, notifications, pushes }:
//
//   page, context              its Playwright page and browser context
//   await drive(...words)      a drive command the host answers in the page, as web-drive.mjs
//                               sends it; it throws what the host says when it fails, and
//                               `paint FILE …` answers the painting's bytes, writing no file
//   await close()              closes its page, and waits until the server saw its connection end
//   await openPage(query, shows)   opens the host on a new page of the context (after the test
//                               closed `page`, say), with `query` before `automation` in its
//                               address, and waits until it shows `shows`: its workspace's file
//                               tree if not given
//   await deliverPush(data)    has the context's service worker take a push whose payload is
//                               data (bytes or text), as a push service would deliver it, and
//                               resolves once the worker has handled it, with a tab or without
//   await notifications()      every notification the worker showed, in order
//   await pushes.next()        the payload of the next push the server posted to the account's
//                               endpoint, decrypted (RFC 8291) as the browser would
//
// The test stands in for the push service. Headless Chromium has none and never grants the
// permission to show notifications, so each page is given a subscription to an endpoint the
// test serves (Notification.permission, PushManager.subscribe and getSubscription), be-server
// is let push to it (--push-host, --allow-local-push-endpoints), and the worker's
// showNotification and getNotifications keep what it shows instead of showing it. sw.js and
// push.js are otherwise the real ones. A push is dispatched in the worker rather than through
// DevTools' ServiceWorker.deliverPushMessage, which carries text only and needs a page.
//
// The test fails by throwing. The browser is BE3_CHROME when set, else Playwright's Chromium.
// It draws with WebGL on SwiftShader, as `web-dev --webgl` does.

import { execFileSync, spawn } from "node:child_process";
import { createDecipheriv, createECDH, createHmac, randomBytes } from "node:crypto";
import { closeSync, openSync } from "node:fs";
import { mkdtemp, readdir, readFile, rm } from "node:fs/promises";
import { createServer as createHttpServer } from "node:http";
import { createServer } from "node:net";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { launch } from "./browser.mjs";
import { signIn } from "./web-sign-in.mjs";

const TIMEOUT = 120;
// How long a whole test may run, under the build server's own limit, which kills it without its
// output: past it the test fails naming the step it was on.
const TEST_TIMEOUT = 480;
// The step the test is on (a drive command, or another of the account's calls), which a test that
// runs out of time names.
let step = "starting";
const { DatabaseSync } = createRequire(import.meta.url)("node:sqlite");
// The page's size. SwiftShader draws every pixel on the CPU, and the build server is short of CPU: at 1280×800
// these tests took a third more CPU than at this size, which is still the desktop layout.
const VIEWPORT = { width: 960, height: 600 };
const option = (name) => process.argv.find((argument) => argument.startsWith(`--${name}=`))?.slice(name.length + 3);
const bundle = resolve(option("bundle"));
const server = resolve(option("server"));
let caddy = resolve(option("caddy"));
const caddyfile = resolve(option("caddyfile"));
const script = process.argv.slice(2).find((argument) => !argument.startsWith("--"));
if (!bundle || !server || !caddy || !caddyfile || !script) {
    console.error("usage: web-host-test.mjs --bundle=DIR --server=BIN --caddy=DIR --caddyfile=FILE TEST.mjs");
    process.exit(2);
}
caddy = join(caddy, "caddy");

// `server`, listening on a loopback port the kernel gives it. A port is never picked and let go
// of for a program to take after: another test on the machine may take it first.
function listening(server) {
    return new Promise((done, failed) => {
        server.once("error", failed);
        server.listen(0, "127.0.0.1", () => done(server));
    });
}

async function served(url, seconds) {
    const deadline = Date.now() + seconds * 1000;
    while (Date.now() < deadline) {
        try {
            if ((await fetch(url)).ok) return;
        } catch {}
        await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error(`${url} was not served within ${seconds} s`);
}

// Waits until `check()` resolves to something truthy, which it returns: for state outside the
// page that nothing announces, such as the server's database.
async function until(check, what, seconds = TIMEOUT) {
    const deadline = Date.now() + seconds * 1000;
    for (;;) {
        const found = await check();
        if (found) return found;
        if (Date.now() > deadline) throw new Error(`${what} did not happen within ${seconds} s`);
        await new Promise((resolve) => setTimeout(resolve, 100));
    }
}

// A queue of values, each taken once by `next()`, which fails naming `what` once TIMEOUT passes
// with none.
function queue(what) {
    const held = [];
    const waiting = [];
    return {
        push(value) {
            const taker = waiting.shift();
            if (taker) taker(value);
            else held.push(value);
        },
        next() {
            if (held.length) return Promise.resolve(held.shift());
            return new Promise((resolve, reject) => {
                const timer = setTimeout(() => {
                    waiting.splice(waiting.indexOf(taker), 1);
                    reject(new Error(`no ${what} came within ${TIMEOUT} seconds`));
                }, TIMEOUT * 1000);
                const taker = (value) => {
                    clearTimeout(timer);
                    resolve(value);
                };
                waiting.push(taker);
            });
        },
    };
}

// The push service the test stands in for: endpoints it serves, and the keys of the one
// subscription every page is given, which it decrypts what the server posts with
// (RFC 8291's aes128gcm).
const receiver = createECDH("prime256v1");
receiver.generateKeys();
const pushAuth = randomBytes(16);

function hmac(key, ...data) {
    const mac = createHmac("sha256", key);
    for (const part of data) mac.update(part);
    return mac.digest();
}

function decryptPush(body) {
    const salt = body.subarray(0, 16);
    const idLength = body[20];
    const sender = body.subarray(21, 21 + idLength);
    const encrypted = body.subarray(21 + idLength);
    const shared = receiver.computeSecret(sender);
    const keyInfo = Buffer.concat([Buffer.from("WebPush: info\0"), receiver.getPublicKey(), sender]);
    const ikm = hmac(hmac(pushAuth, shared), keyInfo, Buffer.from([1]));
    const prk = hmac(salt, ikm);
    const key = hmac(prk, Buffer.from("Content-Encoding: aes128gcm\0"), Buffer.from([1])).subarray(0, 16);
    const nonce = hmac(prk, Buffer.from("Content-Encoding: nonce\0"), Buffer.from([1])).subarray(0, 12);
    const decipher = createDecipheriv("aes-128-gcm", key, nonce);
    decipher.setAuthTag(encrypted.subarray(encrypted.length - 16));
    const padded = Buffer.concat([decipher.update(encrypted.subarray(0, encrypted.length - 16)), decipher.final()]);
    // The last record ends in a 2, then any zeros of padding.
    let end = padded.length;
    while (end > 0 && padded[end - 1] === 0) end--;
    if (padded[end - 1] !== 2) throw new Error("a push's padding is not the last record's");
    return new Uint8Array(padded.subarray(0, end - 1));
}

const endpoints = new Map();
function endpointQueue(path) {
    if (!endpoints.has(path)) endpoints.set(path, queue(`push to ${path}`));
    return endpoints.get(path);
}
const pushServer = createHttpServer((request, response) => {
    const chunks = [];
    request.on("data", (chunk) => chunks.push(chunk));
    request.on("end", () => {
        try {
            endpointQueue(request.url).push(decryptPush(Buffer.concat(chunks)));
            response.statusCode = 201;
        } catch (error) {
            console.error(`a push to ${request.url} could not be decrypted: ${error}`);
            response.statusCode = 400;
        }
        response.end();
    });
});

// Gives a page the subscription the test serves. It runs in the page, before its scripts.
function standInPushService({ address, p256dh, auth }) {
    const STORED = "be3-test-push-subscription";
    const bytes = (base64) => Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
    const base64 = (array) => btoa(String.fromCharCode(...array));
    Object.defineProperty(Notification, "permission", { configurable: true, get: () => "granted" });
    Notification.requestPermission = async () => "granted";
    const subscription = (serverKey) => ({
        endpoint: address,
        expirationTime: null,
        options: { userVisibleOnly: true, applicationServerKey: bytes(serverKey).buffer },
        getKey: (name) => bytes(name === "p256dh" ? p256dh : auth).buffer,
        async unsubscribe() {
            localStorage.removeItem(STORED);
            return true;
        },
    });
    PushManager.prototype.subscribe = async function ({ applicationServerKey }) {
        const key = ArrayBuffer.isView(applicationServerKey)
            ? new Uint8Array(applicationServerKey.buffer, applicationServerKey.byteOffset, applicationServerKey.byteLength)
            : new Uint8Array(applicationServerKey);
        localStorage.setItem(STORED, base64(key));
        return subscription(base64(key));
    };
    PushManager.prototype.getSubscription = async function () {
        const held = localStorage.getItem(STORED);
        return held === null ? null : subscription(held);
    };
}

// Keeps what the worker shows instead of showing it. It runs in the worker.
function standInNotifications() {
    if (self.beTestNotifications) return;
    const shown = [];
    let onScreen = [];
    self.beTestNotifications = shown;
    self.registration.showNotification = async (title, options = {}) => {
        const notification = {
            title,
            body: options.body ?? "",
            tag: options.tag ?? "",
            renotify: options.renotify ?? false,
            data: options.data ?? null,
        };
        shown.push(notification);
        onScreen = onScreen.filter((held) => !held.tag || held.tag !== notification.tag);
        onScreen.push(notification);
    };
    self.registration.getNotifications = async ({ tag } = {}) =>
        onScreen
            .filter((held) => tag === undefined || held.tag === tag)
            .map((held) => ({
                ...held,
                close() {
                    onScreen = onScreen.filter((other) => other !== held);
                },
            }));
}

// Hands `data` to the worker's push listeners as the browser would, and resolves once what they
// gave waitUntil settles. It runs in the worker.
async function dispatchPush(data) {
    const waited = [];
    const event = new PushEvent("push", typeof data === "string" ? { data } : { data: new Uint8Array(data) });
    Object.defineProperty(event, "waitUntil", { value: (promise) => waited.push(promise) });
    self.dispatchEvent(event);
    await Promise.all(waited);
}

// How many processes the machine's kernel has killed for want of memory since it started.
async function killedForMemory() {
    const counts = await readFile("/proc/vmstat", "utf8").catch(() => "");
    return Number(counts.match(/^oom_kill (\d+)$/m)?.[1] ?? 0);
}
const killedBefore = await killedForMemory();

// Chromium's singleton socket lives in TMPDIR, and buck's is too long a path for a Unix socket.
const directory = await mkdtemp("/tmp/be3-web-host-test-");
const serverLog = join(directory, "server.log");
const serverData = join(directory, "server");
// Playwright, loaded as the browser launches, writes what Chromium says to its own output there: a
// page whose process ends itself says why nowhere else.
process.env.DEBUG = "pw:browser";
process.env.DEBUG_FILE = join(directory, "chromium.log");
const children = [];
// Rejects once a process it started ends, which none does before the test closes them, so
// whatever may wait for one is waited for through `unlessOneEnds`.
let endedEarly;
const oneEnded = new Promise((_, reject) => (endedEarly = reject));
oneEnded.catch(() => {});
const unlessOneEnds = (waited) => Promise.race([waited, oneEnded]);
// The process writes its log itself, so what it says as it ends is there. `listener` is a socket
// it takes over, as its descriptor 3.
const start = (program, args, env, log, listener) => {
    const file = openSync(log, "w");
    const child = spawn(program, args, {
        env: { ...process.env, ...env },
        stdio: ["ignore", file, file, ...(listener ? [listener._handle.fd] : [])],
    });
    closeSync(file);
    child.once("exit", (code, signal) => endedEarly(new Error(`${program} ended with ${signal ?? code}`)));
    children.push(child);
    return child;
};
// How a process it started stands: how it ended, or, while it runs, its state and what each of
// its threads waits for in the kernel.
async function standing(child) {
    const name = child.spawnfile.split("/").at(-1);
    if (child.exitCode !== null || child.signalCode !== null)
        return `${name} ended with ${child.signalCode ?? child.exitCode}`;
    const read = (file) => readFile(`/proc/${child.pid}/${file}`, "utf8").catch(() => "?");
    const state = (await read("status")).match(/^State:\s*(.*)$/m)?.[1];
    const threads = await readdir(`/proc/${child.pid}/task`).catch(() => []);
    const waits = await Promise.all(threads.map((thread) => read(`task/${thread}/wchan`)));
    return `${name} runs, ${state}, its threads in: ${waits.join(" ")}`;
}
// The accounts' pages, and the requests each context has open, which a failure tells of.
const accounts = [];
// What `opened`'s page shows and waits for, as far as it answers.
async function pageStanding({ name, page, requests }) {
    const shown = page.evaluate(async () => {
        const app = await import(new URL("be_host.js", document.baseURI).href);
        return app.automate(["--no-settle", "tree"], 5000);
    });
    const late = new Promise((done) => setTimeout(() => done("the page does not answer"), 10_000));
    const list = (of) => of.map((line) => `\n  ${line}`).join("") || " none";
    return [
        `--- ${name}'s page at ${page.url()}`,
        `workers:${list(page.workers().map((worker) => worker.url()))}`,
        `open requests:${list([...requests].map((request) => `${request.method()} ${request.url()}`))}`,
        `what it shows:\n${await Promise.race([shown.catch(String), late])}`,
    ].join("\n");
}

await listening(pushServer);
const push = pushServer.address().port;
// The page's socket, which Caddy takes over once be-server says where it listens.
const listener = await listening(createServer());
const origin = `http://127.0.0.1:${listener.address().port}`;
let failed = true;
let browser;
try {
    start(
        server,
        [
            "--build-info-file", join(bundle, "build-info.json"),
            "--addr", "127.0.0.1:0",
            "--data-dir", serverData,
            "--allow-login", "--allow-registration",
            "--auth-origin", origin,
            "--push-host", "127.0.0.1",
            "--allow-local-push-endpoints",
        ],
        { NO_COLOR: "1" },
        serverLog,
    );
    const said = async () => (await readFile(serverLog, "utf8")).match(/be-server listening address=(\S+)/)?.[1];
    const backend = await unlessOneEnds(until(said, "be-server listening"));
    start(
        caddy,
        ["run", "--adapter", "caddyfile", "--config", caddyfile],
        {
            BE3_SITE: origin,
            BE3_BIND: "fd/3",
            BE3_BACKEND_URL: backend,
            BE3_WEB_ROOT: bundle,
            CADDY_ADMIN: `unix/${join(directory, "admin.sock")}`,
            HOME: directory,
            XDG_DATA_HOME: directory,
            XDG_CONFIG_HOME: directory,
        },
        join(directory, "caddy.log"),
        listener,
    );
    listener.close();
    await unlessOneEnds(served(`${origin}/`, 30));

    browser = await launch({
        args: ["--disable-features=WebGPU", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
        temporary: directory,
    });

    const account = async ({ name, email }, apart) => {
        const slug = name.toLowerCase();
        const context = await browser.newContext({ viewport: VIEWPORT });
        await context.addInitScript(standInPushService, {
            address: `http://127.0.0.1:${push}/push/${slug}`,
            p256dh: receiver.getPublicKey().toString("base64"),
            auth: pushAuth.toString("base64"),
        });
        // The worker that registered last, its stand-in notifications installed.
        let worker;
        context.on("serviceworker", (started) => {
            worker = started.evaluate(standInNotifications).then(() => started);
            worker.catch(() => {});
        });
        const opened = {
            name,
            context,
            pushes: endpointQueue(`/push/${slug}`),
            requests: new Set(),
        };
        accounts.push(opened);
        context.on("request", (request) => opened.requests.add(request));
        context.on("requestfinished", (request) => opened.requests.delete(request));
        context.on("requestfailed", (request) => opened.requests.delete(request));
        const watch = (page) => {
            page.on("console", (message) => console.log(`[${slug} ${message.type()}] ${message.text()}`));
            page.on("pageerror", (error) => console.log(`[${slug} error] ${error}`));
        };
        opened.drive = async (...words) => {
            // `paint FILE …` (after any options, as drive's) answers the painting's bytes, which
            // the page is asked for without the file it would go to.
            const command = words.findIndex((word) => !word.startsWith("--"));
            const at = words[command] === "paint" ? command + 1 : -1;
            const asked = at > 0 ? words.filter((_, index) => index !== at) : words;
            step = `${name}: drive ${asked.join(" ")}`;
            const { text, bytes, error } = await opened.page.evaluate(
                async ({ words, timeout }) => {
                    await globalThis.blockStarted;
                    const app = await import(new URL("be_host.js", document.baseURI).href);
                    try {
                        const answer = await app.automate(words, timeout);
                        return typeof answer === "string" ? { text: answer } : { bytes: Array.from(answer) };
                    } catch (error) {
                        return { error: String(error?.message ?? error) };
                    }
                },
                { words: asked, timeout: TIMEOUT * 1000 },
            );
            if (error !== undefined) {
                const shown = words[0] === "tree" ? "" : await opened.drive("--no-settle", "tree").catch(() => "");
                throw new Error(`${name}: drive ${words.join(" ")}: ${error}\nWhat the host shows:\n${shown}`);
            }
            return bytes === undefined ? text : Uint8Array.from(bytes);
        };
        // The host takes its window's size from a resize, as web-dev's `drive size` gives it.
        // It is ready once it shows `shows`.
        const ready = async (shows = 'TreeItem "My files"') => {
            await opened.page.setViewportSize({ ...VIEWPORT, width: VIEWPORT.width - 1 });
            await opened.page.setViewportSize(VIEWPORT);
            await opened.page.waitForFunction(() => globalThis.blockStarted !== undefined, null, {
                timeout: TIMEOUT * 1000,
            });
            await opened.drive("settle");
            await opened.drive("wait", shows);
            await opened.drive("settle");
        };
        opened.openPage = async (query, shows) => {
            opened.page = await context.newPage();
            watch(opened.page);
            await opened.page.goto(`${origin}/?${query ? `${query}&` : ""}automation`);
            await ready(shows);
        };
        // Closes its page and waits until the server has seen the page's connection end (be-server
        // logs it, naming the account): only then is the account no longer connected, for whom a
        // push is sent, which a closed tab does not tell the server at once. It closes the page
        // settled, as a person closes a tab whose work is done: a run that ends mid-work (an
        // answer it awaits, what a push it was sent fetches) starts the next on the account list
        // (be-host-core's `StackState::open`), where `openPage` would wait for good.
        opened.close = async () => {
            await opened.drive("settle");
            const database = new DatabaseSync(join(serverData, "metadata.sqlite"), { readOnly: true });
            const id = (() => {
                try {
                    return database.prepare("SELECT id FROM accounts WHERE email = ?").get(email)?.id;
                } finally {
                    database.close();
                }
            })();
            const ended = async () =>
                (await readFile(serverLog, "utf8"))
                    // Its fields are coloured: `account=` is split by escapes.
                    .replace(/\x1b\[[0-9;]*m/g, "")
                    .split("\n")
                    .filter((line) => line.includes("a connection ended") && line.includes(`account=${id}`)).length;
            const before = await ended();
            await opened.page.close();
            await until(async () => (await ended()) > before, `the server seeing ${name}'s page's connection end`);
        };
        opened.deliverPush = async (data) => {
            if (!worker) throw new Error(`${name}: no service worker is registered`);
            const bytes = typeof data === "string" ? data : Array.from(data);
            step = `${name}: a push delivered`;
            await (await worker).evaluate(dispatchPush, bytes);
        };
        opened.notifications = async () => {
            if (!worker) return [];
            step = `${name}: the notifications read`;
            return (await worker).evaluate(() => self.beTestNotifications);
        };

        opened.page = await context.newPage();
        watch(opened.page);
        const invite = execFileSync(server, ["invite-code", "create", "--data-dir", serverData], {
            encoding: "utf8",
        }).trim();
        // The block stack is the root's instance's, which keeps its own accounts: the page signs
        // in there, through the root.
        if (apart) {
            await context.route("**/build-info.json", async (route) => {
                const response = await route.fetch();
                const default_server = { name: "Server", api_url: apart, auth_url: `${origin}/auth`, gateway_required: false };
                await route.fulfill({ response, json: { ...(await response.json()), default_server } });
            });
            await opened.page.goto(`${origin}/?automation`);
            await opened.page.waitForFunction(() => globalThis.blockStarted !== undefined, null, { timeout: TIMEOUT * 1000 });
            for (const target of ['Button "Add account"', "#account.default", 'Button "Continue"']) {
                await opened.drive("wait", target);
                await opened.drive("click", target);
            }
        } else {
            await opened.page.goto(`${origin}/?dev-workspace&automation`);
        }
        await signIn(opened.page, serverLog, invite, TIMEOUT, { name, email });
        if (apart) {
            // The dev workspace's opens by itself.
            await opened.drive("wait", 'Button "Personal"');
            await opened.drive("click", 'Button "Personal"');
        }
        await ready();
        return opened;
    };

    const test = await unlessOneEnds(account({ name: "Dev", email: "dev@localhost" }));
    Object.assign(test, {
        account: (name, apart) => account({ name, email: `${name.toLowerCase()}@localhost` }, apart),
        serverLog,
        endpoints: async () => {
            const database = new DatabaseSync(join(serverData, "metadata.sqlite"), { readOnly: true });
            try {
                return database
                    .prepare("SELECT account_id AS account, address FROM push_endpoints")
                    .all()
                    .map((row) => ({ ...row }));
            } finally {
                database.close();
            }
        },
        until,
    });
    const run = (await import(pathToFileURL(resolve(script)).href)).default;
    let timer;
    const outrun = new Promise((_, reject) => {
        timer = setTimeout(
            () => reject(new Error(`the test ran past ${TEST_TIMEOUT} seconds at ${step}`)),
            TEST_TIMEOUT * 1000,
        );
    });
    try {
        await unlessOneEnds(Promise.race([run(test), outrun]));
    } finally {
        clearTimeout(timer);
    }
    console.log(`${script} passed`);
    failed = false;
} catch (error) {
    console.error(`${script} failed: ${error?.stack ?? error}`);
    const killed = (await killedForMemory()) - killedBefore;
    if (killed > 0) console.error(`the machine's kernel killed ${killed} processes for memory meanwhile`);
    for (const child of children) console.error(await standing(child));
    for (const opened of accounts) if (opened.page && !opened.page.isClosed()) console.error(await pageStanding(opened));
    for (const log of ["server.log", "caddy.log", "chromium.log"]) {
        try {
            const text = await readFile(join(directory, log), "utf8");
            console.error(`--- the end of ${log}\n${text.split("\n").slice(-40).join("\n")}`);
        } catch {}
    }
} finally {
    await browser?.close();
    pushServer.close();
    for (const child of children) child.kill();
    await rm(directory, { recursive: true, force: true });
}
process.exit(failed ? 1 : 0);
