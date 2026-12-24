// The service worker that opens the host without a network, and fetches of a new build only what
// changed.
//
// A page's own requests of a build (the bundle: hashes.json lists every file of it with its
// SHA-256) are answered from what is kept under that hash, whichever build it was fetched for, and
// each file fetched is kept once its bytes are found to hash to it. The build a page belongs to is
// named by its base: /data/BUILD/web/ when deployed, else the page's own directory.
//
// One build is `kept`: the one opened without a network, its page and its list together. The page
// says once its host settled (host.js); if everything a start of it needs is kept by then, its
// build becomes the kept one, and what neither it nor a build an open page belongs to lists is
// deleted. Until then a page closed partway leaves the build kept before it whole. An answer
// carries its headers, so the page is still cross-origin isolated when it comes from here.
//
// The page registers this with the page's own directory as its scope
// (host.js), which is what it has to cover to answer for the page itself: the
// bundle's root here, and / when deployed, where this is the bundle's copy
// under /data/BUILD/web/ and the CDN allows it the wider scope
// (projects/be3/guides/hosting.md, The CDN).

const CACHE = "be-host";
const SCOPE = self.registration.scope;
// What entries are kept under: a file by its hash, one asked for and not kept yet by its hash too, a
// build by its base, and the kept build.
const fileKey = (hash) => `${SCOPE}?file=${hash}`;
const missingKey = (hash) => `${SCOPE}?missing=${hash}`;
const buildKey = (base) => `${base}?build`;
const KEPT = `${SCOPE}?kept`;
const HASHES = "hashes.json";
// Written as the build is deployed, so it is in no list of hashes: a build holds it itself.
const BUILD_INFO = "build-info.json";

// The first worker takes the page that registered it. A later build's waits, as workers do, until no
// page is open: one that took over a page as it loaded left what that had asked the old worker for
// unanswered, and the page waited for good.
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

// The server's own paths, and other origins, are never answered here.
function answers(request) {
    if (request.method !== "GET" || request.headers.has("range")) {
        return false;
    }
    const url = new URL(request.url);
    if (url.origin !== self.location.origin) {
        return false;
    }
    return !(url.pathname.startsWith("/api") || url.pathname === "/auth" || url.pathname.startsWith("/auth/"));
}

// A deployed build's directory, whose files never change.
const DEPLOYED = /^\/data\/[^/]+\/web\//;
const deployed = (base) => DEPLOYED.test(new URL(base).pathname);

// The base of the build the file at `url` belongs to.
function baseOf(url) {
    const directory = url.pathname.match(DEPLOYED);
    return directory ? new URL(directory[0], url).href : SCOPE;
}

async function read(cache, key) {
    const found = await cache.match(key);
    return found ? found.json() : null;
}

// The builds pages belong to, by base, as kept under `buildKey`: { base, page, headers, info,
// hashes }, or null for one whose page this never answered.
const builds = new Map();

function build(cache, base) {
    if (!builds.has(base)) {
        builds.set(base, read(cache, buildKey(base)));
    }
    return builds.get(base);
}

// A build not kept (no room) is held for as long as this worker runs.
async function keepBuild(cache, held) {
    builds.set(held.base, Promise.resolve(held));
    await cache.put(buildKey(held.base), Response.json(held)).catch(() => {});
}

async function forgetBuild(cache, base) {
    builds.set(base, Promise.resolve(null));
    await cache.delete(buildKey(base));
}

// Reads the build of a page the network answered with, unless `late()`: a kept page was answered
// meanwhile. One without a list is answered from the network alone.
async function arrived(cache, response, late) {
    const page = await response.text();
    const base = new URL(page.match(/<base href="([^"]*)"/)?.[1] ?? "./", SCOPE).href;
    if (deployed(base) && (await build(cache, base))) {
        return;
    }
    const file = async (name) => {
        const answer = await fetch(base + name, { cache: "no-cache" });
        if (!answer.ok) {
            throw new Error(`${base}${name} could not be fetched: ${answer.status}`);
        }
        return answer;
    };
    try {
        const [hashes, info] = await Promise.all([
            file(HASHES).then((answer) => answer.json()),
            file(BUILD_INFO).then((answer) => answer.text()),
        ]);
        if (!late()) {
            await keepBuild(cache, { base, page, headers: [...response.headers], info, hashes });
        }
    } catch {
        if (!late()) {
            await forgetBuild(cache, base);
        }
    }
}

// How long the network may stay silent before the kept page is answered, as on
// a connection that is up but passes nothing.
const PATIENCE = 3000;

// The page itself comes from the network, so an online page is always the build that is deployed,
// and else from the kept build, whatever address it was opened at.
async function page(cache, request) {
    let late = false;
    const fetched = fetch(request, { cache: "no-cache" }).then(async (response) => {
        if (response.ok && response.type === "basic") {
            await arrived(cache, response.clone(), () => late).catch(() => {});
        }
        return response;
    });
    const kept = await read(cache, KEPT);
    if (!kept) {
        return fetched;
    }
    let timer;
    const silent = new Promise((resolve) => (timer = setTimeout(resolve, PATIENCE, null)));
    const answer = await Promise.race([fetched.catch(() => null), silent]);
    clearTimeout(timer);
    if (answer) {
        return answer;
    }
    late = true;
    await keepBuild(cache, kept);
    return new Response(kept.page, { headers: kept.headers });
}

async function sha256(bytes) {
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

// Files being kept, each by a promise that never fails.
const keeping = new Set();

// Keeps the file `fetched` answers with under `hash`. Until it is, it is missing, and no build that
// lists it is whole: one cut short, or another build's bytes during a deploy, stays so, as does
// one this worker is stopped over. With no room for that either, its build is forgotten, and runs
// from the network.
function keep(cache, base, hash, fetched) {
    const kept = (async () => {
        const missing = cache.put(missingKey(hash), new Response()).then(
            () => true,
            () => false,
        );
        try {
            const response = await fetched;
            const bytes = await response.clone().arrayBuffer();
            if ((await sha256(bytes)) !== hash) {
                throw new Error(`${response.url} is not the file its build lists`);
            }
            // WebAssembly keeps the address it came from, by which the browser keeps its compiled code.
            // Anything else loses it: a script of the next build that lists it would import what is
            // beside it from this one.
            const wasm = response.headers.get("content-type") === "application/wasm";
            await cache.put(fileKey(hash), wasm ? response : new Response(bytes, { headers: response.headers }));
            await missing;
            await cache.delete(missingKey(hash));
        } catch (error) {
            console.warn("a file could not be kept", error);
            if (!(await missing)) {
                await forgetBuild(cache, base).catch(() => {});
            }
        }
    })();
    keeping.add(kept);
    return kept.then(() => keeping.delete(kept));
}

async function file(cache, event) {
    const { request } = event;
    const url = new URL(request.url);
    const base = baseOf(url);
    const held = await build(cache, base);
    const name = decodeURIComponent(url.origin + url.pathname).slice(base.length);
    if (held && name === BUILD_INFO) {
        return new Response(held.info, { headers: { ...Object.fromEntries(held.headers), "content-type": "application/json" } });
    }
    const hash = held && Object.hasOwn(held.hashes, name) ? held.hashes[name] : null;
    const found = hash && (await cache.match(fileKey(hash)));
    if (found) {
        return found;
    }
    // A file not under /data/ keeps its name across builds, so the browser's cache would answer
    // with another build's.
    const fetched = fetch(request, deployed(base) ? {} : { cache: "no-cache" });
    if (hash) {
        // Kept beside the page, which reads the answer as it arrives: a module compiles as it streams.
        event.waitUntil(keep(cache, base, hash, fetched.then((response) => response.clone())));
    }
    return fetched;
}

self.addEventListener("fetch", (event) => {
    const { request } = event;
    if (!answers(request)) {
        return;
    }
    const answer = async () => {
        // A browser that opens no cache, as some private windows do, has the network.
        const cache = await caches.open(CACHE).catch(() => null);
        if (!cache) {
            return fetch(request);
        }
        return request.mode === "navigate" ? page(cache, request) : file(cache, event);
    };
    event.respondWith(answer());
});

// What a page's shared Web Lock on its build is named by, before its base (host.js).
const OPEN = "be-host-build ";

// The host of a page of the build at `base` settled: its build becomes the kept one, if a start of
// it needs no network, and what no build in use lists goes.
async function settled(base) {
    const cache = await caches.open(CACHE);
    await Promise.all(keeping);
    const kept = await read(cache, KEPT);
    if (!kept && !(await build(cache, base))) {
        // The first page, which was here before this worker.
        await arrived(cache, await fetch(SCOPE, { cache: "no-cache" }), () => false);
    }
    const next = await build(cache, base);
    if (!next) {
        return;
    }
    // A start of it needs what it asked for, and may need what the kept build had used.
    const entries = async () => new Set((await cache.keys()).map(({ url }) => url));
    const before = await entries();
    for (const [name, hash] of Object.entries(next.hashes)) {
        const used = kept && Object.hasOwn(kept.hashes, name) && before.has(fileKey(kept.hashes[name]));
        if (before.has(missingKey(hash)) || (used && !before.has(fileKey(hash)))) {
            await keep(cache, base, hash, fetch(base + name));
        }
    }
    const after = await entries();
    if (!(await build(cache, base)) || Object.values(next.hashes).some((hash) => after.has(missingKey(hash)))) {
        return;
    }
    await cache.put(KEPT, Response.json(next));
    if (!navigator.locks) {
        return;
    }
    const { held } = await navigator.locks.query();
    const open = held.filter(({ name }) => name.startsWith(OPEN)).map(({ name }) => name.slice(OPEN.length));
    const wanted = new Set([KEPT]);
    for (const used of new Set([base, ...open])) {
        wanted.add(buildKey(used));
        for (const hash of Object.values((await build(cache, used))?.hashes ?? {})) {
            wanted.add(fileKey(hash)).add(missingKey(hash));
        }
    }
    for (const gone of [...builds.keys()].filter((known) => !wanted.has(buildKey(known)))) {
        builds.delete(gone);
    }
    for (const entry of await cache.keys()) {
        if (!wanted.has(entry.url)) {
            await cache.delete(entry);
        }
    }
}

self.addEventListener("message", (event) => {
    if (event.data?.settled) {
        event.waitUntil(settled(event.data.settled).catch((error) => console.warn("the build could not be kept", error)));
    }
});

// Push notifications (projects/be3/plans/notifications.md).
//
// The browser decrypts a Web Push payload (RFC 8291) before the worker sees it,
// so `event.data` is a be_block_protocol::PushMessage: 16 bytes each of
// organization, block and sender, then the sealed text, which only the page can
// open. The worker therefore asks the open windows to open it, and shows what
// the first to answer says; with no window, no answer in time or no key, it
// shows a notification naming nothing, since a push must always show one.
// Notification text is plaintext on a lock screen: hiding it is a follow-up.

// How long a window may take to answer, and how long a shown push is kept to
// recognise a repeat of: MAX_NOTIFICATION_AGE_MILLISECONDS, which a device
// refuses a push older than.
const ANSWER_WITHIN = 3000;
const KEEP_SHOWN = 2 * 24 * 60 * 60 * 1000;
// How long what a pressed notification opens waits for a window that is still loading.
const OPEN_WITHIN = 30000;
const GENERIC = { title: "New message", body: "", tag: "new-message" };

function uuid(bytes, at) {
    const hex = Array.from(bytes.subarray(at, at + 16), (byte) => byte.toString(16).padStart(2, "0")).join("");
    return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

// Whether the bytes are a push: 48 bytes of ids, then the sealed text.
function isPush(bytes) {
    return bytes.length > 48;
}

async function digest(bytes) {
    const hash = await crypto.subtle.digest("SHA-256", bytes.subarray(48));
    return Array.from(new Uint8Array(hash).subarray(0, 16), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function database() {
    return new Promise((resolve, reject) => {
        // Version 2 keeps no text: an earlier version's store is dropped.
        const request = indexedDB.open("be-push", 2);
        request.onupgradeneeded = () => {
            if (request.result.objectStoreNames.contains("shown")) {
                request.result.deleteObjectStore("shown");
            }
            request.result.createObjectStore("shown");
        };
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });
}

// What was shown for push `id` within KEEP_SHOWN ({ at, tag, data }), or null. Only what pressing
// it opens is kept, never what it said: the text of a sealed message must not rest on this
// device outside the keys' storage. A store that cannot be read answers null: the push shows,
// and may show twice.
async function shownBefore(id) {
    try {
        const open = await database();
        try {
            return await new Promise((resolve, reject) => {
                const read = open.transaction("shown").objectStore("shown").get(id);
                read.onsuccess = () => {
                    const found = read.result;
                    resolve(found && Date.now() - found.at < KEEP_SHOWN ? found : null);
                };
                read.onerror = () => reject(read.error);
            });
        } finally {
            open.close();
        }
    } catch {
        return null;
    }
}

// Keeps that push `id` was shown (under `tag`, what pressing it opens, or none), and drops what is older
// than KEEP_SHOWN, so the store never grows. A failure is the same as not keeping it.
async function recordShown(id, tag, data) {
    try {
        const open = await database();
        try {
            await new Promise((resolve, reject) => {
                const transaction = open.transaction("shown", "readwrite");
                const store = transaction.objectStore("shown");
                const now = Date.now();
                store.put({ at: now, tag, data }, id);
                store.openCursor().onsuccess = (event) => {
                    const cursor = event.target.result;
                    if (cursor) {
                        if (now - cursor.value.at >= KEEP_SHOWN) {
                            cursor.delete();
                        }
                        cursor.continue();
                    }
                };
                transaction.oncomplete = resolve;
                transaction.onerror = () => reject(transaction.error);
            });
        } finally {
            open.close();
        }
    } catch {}
}

// Windows that can be asked, the one in use first.
async function windows() {
    const found = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    const rank = (client) => (client.focused ? 2 : 0) + (client.visibilityState === "visible" ? 1 : 0);
    return found.sort((a, b) => rank(b) - rank(a));
}

// What the first window to answer says to `bytes`: { title, body, opens } of the notification,
// `opens` what pressing it hands back to the page, or null. Every window is asked at once, since one that is waiting
// for another tab to close never answers.
async function asked(bytes) {
    const answers = (await windows()).map(
        (client) =>
            new Promise((resolve) => {
                const channel = new MessageChannel();
                const timer = setTimeout(() => resolve(null), ANSWER_WITHIN);
                channel.port1.onmessage = (event) => {
                    clearTimeout(timer);
                    const answer = event.data;
                    resolve(
                        answer && typeof answer.title === "string" && typeof answer.opens === "string" ? answer : null,
                    );
                };
                client.postMessage({ push: bytes }, [channel.port2]);
            }),
    );
    const settled = answers.map((answer) => answer.then((value) => value ?? new Promise(() => {})));
    return Promise.race([...settled, Promise.all(answers).then(() => null)]);
}

async function show(data) {
    const bytes = new Uint8Array(await data.arrayBuffer());
    const id = isPush(bytes) ? await digest(bytes) : null;
    const before = id ? await shownBefore(id) : null;
    if (before) {
        // The server resent one already shown. What is on screen stays; a push must show
        // something, so one that was dismissed or pressed comes back naming nothing, under
        // its tag, without a sound.
        const tag = before.tag ?? GENERIC.tag;
        if ((await self.registration.getNotifications({ tag })).length === 0) {
            await self.registration.showNotification(GENERIC.title, {
                body: GENERIC.body,
                tag,
                renotify: false,
                data: before.data ?? {},
            });
        }
        return;
    }
    const answer = id ? await asked(bytes) : null;
    const notification = answer
        ? {
              title: answer.title,
              options: {
                  body: typeof answer.body === "string" ? answer.body : "",
                  // A later one that opens the same replaces the earlier, and sounds.
                  tag: answer.opens,
                  renotify: true,
                  data: { opens: answer.opens },
              },
          }
        : { title: GENERIC.title, options: { body: GENERIC.body, tag: GENERIC.tag, data: {} } };
    await self.registration.showNotification(notification.title, notification.options);
    if (id) {
        await recordShown(id, notification.options.tag, notification.options.data);
    }
}

self.addEventListener("push", (event) => {
    event.waitUntil(
        (async () => {
            try {
                if (event.data) {
                    return await show(event.data);
                }
            } catch (error) {
                console.error("a push could not be handled", error);
            }
            await self.registration.showNotification(GENERIC.title, { tag: GENERIC.tag });
        })(),
    );
});

// What a press opens, held until a window that was still loading says it is ready.
let pending = null;

// A press hands what it opens to a window, focusing one that is open.
self.addEventListener("notificationclick", (event) => {
    event.notification.close();
    const named = typeof event.notification.data?.opens === "string" ? event.notification.data.opens : null;
    event.waitUntil(
        (async () => {
            const [client] = await windows();
            if (client) {
                try {
                    await client.focus();
                } catch {}
                if (named) {
                    pending = { open: named, at: Date.now() };
                    client.postMessage({ open: named });
                }
            } else {
                const query = named ? `?open-pushed=${encodeURIComponent(named)}` : "";
                await self.clients.openWindow(new URL(query, self.registration.scope).href);
            }
        })(),
    );
});

// A page that has bound its listener says so, and hears what a press opened while it was
// loading.
self.addEventListener("message", (event) => {
    if (event.data?.ready && pending) {
        if (Date.now() - pending.at < OPEN_WITHIN) {
            event.source?.postMessage({ open: pending.open });
        }
        pending = null;
    }
});

// The push service replaced this browser's subscription: subscribe again with the same
// server key, and tell the windows, which register the new endpoint with the server
// (the page does so whenever it connects, too).
self.addEventListener("pushsubscriptionchange", (event) => {
    event.waitUntil(
        (async () => {
            try {
                const key = event.oldSubscription?.options?.applicationServerKey;
                if (key) {
                    await self.registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
                }
            } catch (error) {
                console.error("the push subscription could not be renewed", error);
            }
            for (const client of await windows()) {
                client.postMessage({ changed: true });
            }
        })(),
    );
});
