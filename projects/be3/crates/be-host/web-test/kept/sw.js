// The worker the page registers: the real sw.js, which the page can also have settle a build and
// hear once it has, keep only so many files (`room`), read nothing of what it keeps (`broken`), or
// have run out what it waits for now (`hurry`), and hear once it kept a page that came late (`late`).
const real = { put: Cache.prototype.put, match: Cache.prototype.match };
const wait = self.setTimeout.bind(self);
const waits = new Set();
self.setTimeout = (run, delay) => {
    waits.add(run);
    return wait(() => waits.delete(run) && run(), delay);
};

const isFile = (key) => String(key.url ?? key).includes("?file=");
const late = Promise.withResolvers();
let room = Infinity;
// One after the other, so that no two find the same room.
let putting = Promise.resolve();
Cache.prototype.put = function (key, response) {
    const put = putting.then(async () => {
        if (isFile(key) && (await this.keys()).filter(isFile).length >= room) {
            throw new DOMException("no room", "QuotaExceededError");
        }
        await real.put.call(this, key, response);
        if (String(key).endsWith("?late")) late.resolve();
    });
    putting = put.catch(() => {});
    return put;
};

importScripts("sw-under-test.js");

self.addEventListener("message", (event) => {
    const said = event.data ?? {};
    if (said.settle) {
        event.waitUntil(
            settled(said.settle)
                .catch((error) => String(error))
                .then((failed) => event.ports[0].postMessage(failed ?? null)),
        );
        return;
    }
    if (said.room !== undefined) {
        room = said.room ?? Infinity;
    }
    if (said.broken !== undefined) {
        Cache.prototype.match = said.broken ? () => Promise.reject(new DOMException("unreadable", "UnknownError")) : real.match;
    }
    if (said.hurry) {
        for (const run of waits) run();
        waits.clear();
    }
    event.waitUntil((said.late ? late.promise : Promise.resolve()).then(() => event.ports[0]?.postMessage(null)));
});
