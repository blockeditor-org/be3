// The worker the page registers: the real sw.js, which the page can also have settle a build and
// hear once it has, keep only so many files (`room`), read nothing of what it keeps (`broken`), or
// have run out what it waits for now (`hurry`).
const real = { put: Cache.prototype.put, match: Cache.prototype.match };
const wait = self.setTimeout.bind(self);
const waits = new Set();
self.setTimeout = (run, delay) => {
    waits.add(run);
    return wait(() => waits.delete(run) && run(), delay);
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
        const isFile = (key) => String(key.url ?? key).includes("?file=");
        Cache.prototype.put = async function (key, response) {
            if (isFile(key) && (await this.keys()).filter(isFile).length >= (said.room ?? Infinity)) {
                throw new DOMException("no room", "QuotaExceededError");
            }
            return real.put.call(this, key, response);
        };
    }
    if (said.broken !== undefined) {
        Cache.prototype.match = said.broken ? () => Promise.reject(new DOMException("unreadable", "UnknownError")) : real.match;
    }
    if (said.hurry) {
        for (const run of waits) run();
        waits.clear();
    }
    event.ports[0]?.postMessage(null);
});
