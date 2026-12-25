// The service worker that opens the host without a network, and fetches of a new build only what
// changed.
//
// A page's own requests of a build (the bundle: hashes.json lists every file of it with its
// SHA-256) are answered from what is kept under that hash, whichever build it was fetched for, and
// each file fetched is kept once its bytes are found to hash to it. The build a page belongs to is
// named by its base: /data/BUILD/web/ when deployed, else the page's own directory.
//
// One build is `kept`: the one opened without a network, its page and its list together. The page
// says once its host settled (host.js); if this answered that page, and everything it asked for is
// kept by then, its build becomes the kept one, and what neither it nor a build an open page
// belongs to lists is deleted. Until then a page closed partway leaves the build kept before it
// whole, unless there is no room for both. An answer carries its headers, so the page is still
// cross-origin isolated when it comes from here.
//
// A worker lives on for as long as any page of its scope is open, through every build deployed
// meanwhile: what a page says to it (host.js), and what it reads of a build, are a format that
// old workers read of new builds.
//
// The page registers this with the page's own directory as its scope
// (host.js), which is what it has to cover to answer for the page itself: the
// bundle's root here, and / when deployed, where this is the bundle's copy
// under /data/BUILD/web/ and the CDN allows it the wider scope
// (projects/be3/guides/hosting.md, The CDN).

const CACHE = "be-host";
const SCOPE = self.registration.scope;
const PAGE = new URL(SCOPE).pathname;
// What entries are kept under: a file by its hash, one asked for and not kept yet by its hash too, a
// build by its base, the kept build, and one whose page came too late to be answered.
const fileKey = (hash) => `${SCOPE}?file=${hash}`;
const missingKey = (hash) => `${SCOPE}?missing=${hash}`;
const buildKey = (base) => `${base}?build`;
const KEPT = `${SCOPE}?kept`;
const LATE = `${SCOPE}?late`;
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
    if (request.mode === "navigate") {
        // The host's own page alone: the downloads are pages and files beside it.
        return url.pathname === PAGE || url.pathname === `${PAGE}index.html`;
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

// How long the network may stay silent before the page, or a file, does without it, as on a
// connection that is up but passes nothing.
const PATIENCE = 3000;

// Null for one that is not there or cannot be read.
async function read(cache, key) {
    const found = await cache.match(key).catch(() => null);
    return found ? found.json().catch(() => null) : null;
}

// The builds pages belong to, by base, as kept under `buildKey`: { base, page, headers, info,
// hashes }, and `full` once it did not fit, or null for one whose page this never answered. `whole` answers it once its list has
// arrived, `soon` that or undefined where the list takes too long.
const builds = new Map();

function known(cache, base) {
    if (!builds.has(base)) {
        // One that cannot be read is forgotten: a file it lists would go unnoticed.
        const whole = cache
            .match(buildKey(base))
            .then((found) => (found ? found.json() : null))
            .catch(() => forgetBuild(cache, base).then(() => null));
        builds.set(base, { whole, soon: whole });
    }
    return builds.get(base);
}

const build = (cache, base) => known(cache, base).whole;

function hold(base, held) {
    const whole = Promise.resolve(held);
    builds.set(base, { whole, soon: whole });
}

// A build not kept (no room) is held for as long as this worker runs.
async function keepBuild(cache, held) {
    hold(held.base, held);
    await put(cache, held, buildKey(held.base), () => Response.json(held)).catch(() => {});
}

async function forgetBuild(cache, base) {
    hold(base, null);
    await cache.delete(buildKey(base)).catch(() => {});
}

// What is kept of the build at `base`, unless its files may have changed since.
const recorded = async (cache, base) => (deployed(base) ? read(cache, buildKey(base)) : null);

// Keeps `answer()`. Where there is no room, what `held` does not list goes first, and with it the
// kept build, if that is another: there is room for one alone. Where even that does not fit, the
// build is `full`: no more of it is kept or fetched to be kept, at this start or any other.
async function put(cache, held, key, answer) {
    try {
        await cache.put(key, answer());
    } catch (error) {
        if (error.name !== "QuotaExceededError") {
            throw error;
        }
        const listed = new Set(Object.values(held.hashes));
        const kept = await read(cache, KEPT);
        const same = kept && Object.values(kept.hashes).every((hash) => listed.has(hash));
        if (!same) {
            await cache.delete(KEPT);
        }
        const wanted = new Set([KEPT, buildKey(held.base)]);
        for (const hash of listed) {
            wanted.add(fileKey(hash)).add(missingKey(hash));
        }
        // An open page of another runs from the network from here on.
        for (const other of [...builds.keys()].filter((base) => base !== held.base)) {
            hold(other, null);
        }
        await clear(cache, wanted);
        try {
            await cache.put(key, answer());
        } catch (error) {
            const full = { ...held, full: true };
            hold(held.base, full);
            await cache.put(buildKey(held.base), Response.json(full)).catch(() => {});
            throw error;
        }
    }
}

async function clear(cache, wanted) {
    for (const entry of await cache.keys()) {
        if (!wanted.has(entry.url)) {
            await cache.delete(entry);
        }
    }
}

// The base of the build that `page` is of.
const baseIn = (page) => new URL(page.match(/<base href="([^"]*)"/)?.[1] ?? "./", SCOPE).href;

// The build of the page the network answered `response` with, once its list has arrived, or null
// for one without a list, which is answered from the network alone.
async function listed(response, page) {
    const base = baseIn(page);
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
        return { base, page, headers: [...response.headers], info, hashes };
    } catch {
        return null;
    }
}

const silence = () => new Promise((resolve) => setTimeout(resolve, PATIENCE));

// The page itself comes from the network, so an online page is always the build that is deployed.
// Without one it comes from the kept build, and where the network is silent for too long from the
// build whose page came too late last time, or else the kept one. The late one is answered once:
// with a network that passes nothing it does not start.
async function page(cache, event) {
    const { request } = event;
    const kept = await read(cache, KEPT);
    let late = false;
    let arrived = false;
    const arriving = (async () => {
        const response = await fetch(request, { cache: "no-cache" });
        if (!response.ok || response.type !== "basic") {
            return response;
        }
        const page = await response.clone().text();
        const base = baseIn(page);
        if (late) {
            const next = await listed(response, page);
            if (next) {
                await cache.put(LATE, Response.json(next)).catch(() => {});
            }
            return response;
        }
        arrived = true;
        event.waitUntil(cache.delete(LATE).catch(() => {}));
        // A deployed build never changes, so one that is known is not asked for again.
        const whole = recorded(cache, base).then((held) => held ?? listed(response, page));
        const held = { whole, soon: Promise.race([whole, silence()]) };
        builds.set(base, held);
        const keepIt = (next) => (next ? keepBuild(cache, next) : forgetBuild(cache, base));
        // Unless the page was opened again meanwhile.
        event.waitUntil(whole.then((next) => builds.get(base) === held && keepIt(next)));
        return response;
    })();
    if (!kept) {
        return arriving;
    }
    event.waitUntil(arriving.catch(() => {}));
    const silent = {};
    const answer = await Promise.race([arriving.catch(() => null), silence().then(() => silent)]);
    if (arrived || (answer && answer !== silent)) {
        return arriving;
    }
    late = true;
    let next = kept;
    if (answer === silent) {
        next = (await read(cache, LATE)) ?? kept;
        await cache.delete(LATE).catch(() => {});
    }
    await keepBuild(cache, (await recorded(cache, next.base)) ?? next);
    return new Response(next.page, { headers: next.headers });
}

async function sha256(bytes) {
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

// Files being kept, each by a promise that never fails.
const keeping = new Set();

// Keeps the file `fetched` answers with under `hash`, for the build `held`. Until it is, it is
// missing, and no build that lists it is whole: one cut short, or another build's bytes during a
// deploy, stays so, as does one this worker is stopped over. With no room for that either, its
// build is forgotten, and runs from the network.
function keep(cache, held, hash, fetched) {
    const kept = (async () => {
        const missing = put(cache, held, missingKey(hash), () => new Response()).then(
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
            const answer = () => (wasm ? response.clone() : new Response(bytes, { headers: response.headers }));
            await put(cache, held, fileKey(hash), answer);
            await missing;
            await cache.delete(missingKey(hash));
        } catch (error) {
            console.warn("a file could not be kept", error);
            if (!(await missing) && !(await build(cache, held.base))?.full) {
                await forgetBuild(cache, held.base);
            }
        }
    })();
    keeping.add(kept);
    return kept.then(() => keeping.delete(kept));
}

const hashOf = (held, name) => (held && Object.hasOwn(held.hashes, name) ? held.hashes[name] : null);

async function file(cache, event) {
    const { request } = event;
    const url = new URL(request.url);
    const base = baseOf(url);
    const { whole, soon } = known(cache, base);
    const held = await soon;
    const name = decodeURIComponent(url.origin + url.pathname).slice(base.length);
    if (held && name === BUILD_INFO) {
        return new Response(held.info, { headers: { ...Object.fromEntries(held.headers), "content-type": "application/json" } });
    }
    const hash = hashOf(held, name);
    const found = hash && (await cache.match(fileKey(hash)).catch(() => null));
    if (found) {
        return found;
    }
    // A file not under /data/ keeps its name across builds, so the browser's cache would answer
    // with another build's.
    const fetched = fetch(request, deployed(base) ? {} : { cache: "no-cache" });
    if ((hash && !held.full) || held === undefined) {
        // Kept beside the page, which reads the answer as it arrives: a module compiles as it streams.
        // Where the list is late, once that is here.
        const copy = fetched.then((response) => response.clone());
        copy.catch(() => {});
        const keeps = (next) => hashOf(next, name) && !next.full && keep(cache, next, hashOf(next, name), copy);
        event.waitUntil(held ? keeps(held) : whole.then(keeps));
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
        return request.mode === "navigate" ? page(cache, event) : file(cache, event);
    };
    event.respondWith(answer());
});

// What a page's shared Web Lock on its build is named by, before its base (host.js).
const OPEN = "be-host-build ";

// The host of a page of the build at `base` settled: its build becomes the kept one, if a start of
// it needs no network, and what no build in use lists goes. A page this did not answer, as the one
// that registered it, had files this knows nothing of: its build is kept from its next start.
async function settled(base) {
    const cache = await caches.open(CACHE);
    await build(cache, base);
    await Promise.all(keeping);
    const next = await build(cache, base);
    const kept = await read(cache, KEPT);
    if (!next || next.full) {
        return;
    }
    // A start of it needs what it asked for, and may need what the kept build had used.
    const entries = async () => new Set((await cache.keys()).map(({ url }) => url));
    const before = await entries();
    for (const [name, hash] of Object.entries(next.hashes)) {
        const used = kept && Object.hasOwn(kept.hashes, name) && before.has(fileKey(kept.hashes[name]));
        if (before.has(missingKey(hash)) || (used && !before.has(fileKey(hash)))) {
            await keep(cache, next, hash, fetch(base + name));
            if ((await build(cache, base))?.full) {
                return;
            }
        }
    }
    const after = await entries();
    if (!(await build(cache, base)) || Object.values(next.hashes).some((hash) => after.has(missingKey(hash)))) {
        return;
    }
    await put(cache, next, KEPT, () => Response.json(next));
    const { held } = await navigator.locks.query();
    const open = held.filter(({ name }) => name.startsWith(OPEN)).map(({ name }) => name.slice(OPEN.length));
    const wanted = new Set([KEPT, LATE]);
    for (const used of new Set([base, ...open])) {
        wanted.add(buildKey(used));
        for (const hash of Object.values((await build(cache, used))?.hashes ?? {})) {
            wanted.add(fileKey(hash)).add(missingKey(hash));
        }
    }
    for (const gone of [...builds.keys()].filter((known) => !wanted.has(buildKey(known)))) {
        builds.delete(gone);
    }
    await clear(cache, wanted);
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
