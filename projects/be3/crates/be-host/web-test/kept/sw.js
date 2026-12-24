// The worker the page registers: the real sw.js, which the page can also have settle a build and
// hear once it has, or keep nothing more (no room) and reach no Web Locks.
importScripts("sw-under-test.js");

const put = Cache.prototype.put;
const locks = navigator.locks;

self.addEventListener("message", (event) => {
    const { settle, room, locked } = event.data ?? {};
    if (room !== undefined) {
        Cache.prototype.put = room ? put : () => Promise.reject(new DOMException("no room", "QuotaExceededError"));
        Object.defineProperty(navigator, "locks", { configurable: true, value: locked ? locks : undefined });
        event.ports[0].postMessage(null);
    }
    if (settle) {
        event.waitUntil(
            settled(settle)
                .catch((error) => String(error))
                .then((failed) => event.ports[0].postMessage(failed ?? null)),
        );
    }
});
