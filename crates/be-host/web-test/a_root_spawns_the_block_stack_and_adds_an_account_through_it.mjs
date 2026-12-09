// The web counterpart of be-host-tests' a_root_in_place_of_the_hosts_ui_spawns_the_block_stack_and_adds_an_account_through_it:
// the page lets its root grant the network, timers, a directory of its own in the origin private
// file system and the sandbox, the root built on be-sdk-root (`?root=be3.root-testing`) spawns the
// block stack's instance in a worker with them, and the instance, whose type modules its own
// worker spawns, adds a local account the root asked for and opens its organization, whose block
// stack it runs.
//
// The harness signed in on the host's own UI; this page opens the test root itself, which shows
// no files for the harness to wait on.

// What the root says in its tree as it goes (be-sdk-root-testing's `CORE_SHOWS`, `STACK_ACCOUNT`
// and `SESSION_SHOWN`).
const CORE_SHOWS = "core-shows:Kept by the stack";
const SESSION_SHOWN = "session-shown";

export default async function (test) {
    const origin = new URL(test.page.url()).origin;
    // One tab at a time holds the host's files (the `block-files` Web Lock).
    await test.page.close();
    test.page = await test.context.newPage();
    test.page.on("console", (message) => console.log(`[root ${message.type()}] ${message.text()}`));
    test.page.on("pageerror", (error) => console.log(`[root error] ${error}`));
    await test.page.goto(`${origin}/?root=be3.root-testing&automation`);
    await test.page.waitForFunction(() => globalThis.blockStarted !== undefined, null, {
        timeout: 120_000,
    });
    await test.drive("settle");
    // F6: the root spawns the stack's instance, starts it, adds the account through it and opens
    // its organization.
    await test.drive("key", "F6");
    await test.drive("wait", `Label "${CORE_SHOWS}"`);
    await test.drive("wait", `Label "${SESSION_SHOWN}"`);
}
