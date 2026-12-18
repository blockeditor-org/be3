// Push notifications on the whole web page (projects/be3/plans/notifications.md), with the real sw.js and
// push.js: Ada writes in a chat Dev shared with her while Dev's tab is closed, be-server pushes
// it to Dev's endpoint, and Dev's service worker shows it under the block's name and Ada's, as
// Dev's device names them, with what she wrote, opened with the block's key. Without a tab to
// open it, or without the key, it shows "New message"; a push delivered again shows nothing new;
// a hidden tab, given no animation frames, still opens one; and signing out has the server
// forget the endpoint.
export default async function (test) {
    const ada = await test.account("Ada");
    // Each press waits for its target and for the page to settle first: without the settle, a
    // press after the picker's "More" landed beside "Chat", and Dev's page closed too soon after
    // its last press opened on the account chooser again (projects/be3/plans/backlog.md, 60).
    const press = async (account, target, ...rest) => {
        await account.drive("wait", target);
        await account.drive("settle");
        await account.drive("click", target, ...rest);
    };

    // Dev and Ada become contacts through Dev's link.
    await press(test, "#file-tree.host-menu");
    await press(test, "#host.menu.contacts");
    await press(test, "#host.contacts.new-link");
    await test.drive("wait", "#host.contacts.link");
    const link = (await test.drive("tree"))
        .split("\n")
        .map((line) => line.split('value="')[1]?.split('"')[0])
        .find((value) => value?.includes("#contact/"));
    await test.drive("key", "Escape");
    await test.drive("wait", "not", 'Dialog "Contacts"');
    await press(ada, "#file-tree.host-menu");
    await press(ada, "#host.menu.contacts");
    await press(ada, "#host.contacts.paste");
    await ada.drive("type", link);
    await press(ada, "#host.contacts.open");
    // The offer comes from the server.
    await ada.drive("wait", "#host.contacts.offered.accept");
    await press(ada, "#host.contacts.offered.accept");
    await ada.drive("wait", 'Label value="Dev"');
    await ada.drive("key", "Escape");
    await ada.drive("wait", "not", 'Dialog "Contacts"');
    // Dev's device hears of Ada as a contact, which it names her by and shares with.
    await press(test, "#file-tree.host-menu");
    await press(test, "#host.menu.contacts");
    await test.drive("wait", 'Label value="Ada"');
    await test.drive("key", "Escape");
    await test.drive("wait", "not", 'Dialog "Contacts"');

    // Dev turns notifications on, which registers this browser's endpoint with the server.
    await press(test, 'Tab "Settings"');
    await test.drive("wait", "#settings.push-device");
    await press(test, "#settings.push-device");
    await test.drive("wait", 'Switch "Notifications on this device" toggled=True');
    const [endpoint] = await test.until(async () => {
        const held = await test.endpoints();
        return held.length > 0 && held;
    }, "the server holding Dev's endpoint");

    // Dev makes a chat, Roadmap, and shares it with Ada, who opens it.
    await press(test, 'Tab "Files"');
    await press(test, "#file-tree.new");
    await press(test, 'MenuItem "New in My files…"');
    await test.drive("wait", "#picker.more");
    await press(test, "#picker.more");
    await press(test, 'ListBoxOption "Chat"');
    await test.drive("wait", 'TextInput "Name" value="Chat"');
    await press(test, 'TextInput "Name" value="Chat"');
    await test.drive("key", "ctrl+a");
    await test.drive("type", "Roadmap");
    await test.drive("key", "Enter");
    await test.drive("wait", 'TreeItem "Roadmap"');
    await test.drive("wait", "#dock.editors.pin.editor.share");
    await press(test, "#dock.editors.pin.editor.share");
    await test.drive("wait", "#share.query");
    await press(test, "#share.query");
    await test.drive("wait", 'TextInput "Add contacts" focused');
    await test.drive("type", "Ada");
    // Ada is suggested once the block's access listing has loaded from the server.
    await test.drive("wait", 'Button "Ada (ada@localhost)"');
    await press(test, 'Button "Ada (ada@localhost)"');
    await test.drive("wait", "#share.add");
    await press(test, "#share.add");
    await test.drive("wait", 'Label value="ada@localhost"');
    await press(test, "#share.close");
    // The share reaches Ada's files from the server.
    await ada.drive("wait", 'TreeItem "Roadmap"');
    await press(ada, 'TreeItem "Roadmap"');
    await ada.drive("wait", "#chat.draft");

    // With Dev's tab closed, Dev is not connected, so what Ada writes is pushed to Dev.
    const says = async (text) => {
        await press(ada, "#chat.draft");
        await ada.drive("type", text);
        await press(ada, "#chat.send");
        return test.pushes.next();
    };
    await test.close();
    const lunch = await says("lunch?");
    const noon = await says("see you at noon");
    const onMyWay = await says("on my way");
    const parking = await says("parking now");

    const expect = (condition, what, shown) => {
        if (!condition) throw new Error(`${what}: ${JSON.stringify(shown, null, 1)}`);
    };
    const generic = (notification) => notification.title === "New message" && notification.body === "";

    // No tab is open to open it with the block's key: it names nothing.
    await test.deliverPush(noon);
    let shown = await test.notifications();
    expect(shown.length === 1 && generic(shown[0]), "with no tab, a push shows New message", shown);

    // With a tab, the page opens it: the block's name, then Ada's and what she wrote.
    await test.openPage();
    await test.deliverPush(lunch);
    shown = await test.notifications();
    expect(shown.length === 2, "a push with a tab open shows one notification", shown);
    expect(shown[1].title === "Roadmap" && shown[1].body === "Ada: lunch?", "it names the block and its sender", shown);

    // The server may send one again: it shows nothing new.
    await test.deliverPush(lunch);
    shown = await test.notifications();
    expect(shown.length === 2, "the same push delivered again shows once", shown);

    // A hidden tab runs no animation frames: the page still opens pushes, two at once too, the
    // root and its block stack's instance stepped in the frames it runs on a task while hidden.
    // The animation frames it asked for meanwhile run once it shows again.
    const visibility = (hidden) =>
        test.page.evaluate((hidden) => {
            if (hidden) {
                window.heldFrames = [];
                window.frameRequester = window.requestAnimationFrame;
                window.requestAnimationFrame = (frame) => window.heldFrames.push(frame);
            }
            Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
            Object.defineProperty(document, "visibilityState", {
                configurable: true,
                get: () => (hidden ? "hidden" : "visible"),
            });
            document.dispatchEvent(new Event("visibilitychange"));
            if (!hidden) {
                window.requestAnimationFrame = window.frameRequester;
                for (const frame of window.heldFrames) window.requestAnimationFrame(frame);
            }
        }, hidden);
    await visibility(true);
    await Promise.all([test.deliverPush(onMyWay), test.deliverPush(parking)]);
    shown = await test.notifications();
    await visibility(false);
    expect(shown.length === 4, "two pushes to a hidden tab show two notifications", shown);
    const bodies = shown.slice(2).map((notification) => notification.body).sort();
    expect(
        shown.slice(2).every((notification) => notification.title === "Roadmap") &&
            bodies[0] === "Ada: on my way" &&
            bodies[1] === "Ada: parking now",
        "a hidden tab names the block and the sender of each",
        shown,
    );

    // Sealed under a key this device does not hold: it names nothing.
    const foreign = Uint8Array.from(lunch, (byte, at) => (at < 48 ? byte : byte ^ 0x5a));
    await test.deliverPush(foreign);
    shown = await test.notifications();
    expect(shown.length === 5 && generic(shown[4]), "without the key, a push shows New message", shown);

    // Signing out has the server forget the endpoint, and drops the browser's subscription.
    await press(test, "#file-tree.host-menu");
    await press(test, "#host.menu.accounts");
    await test.drive("wait", "#account.options.Dev");
    await press(test, "#account.options.Dev");
    await test.drive("wait", 'MenuItem "Log out"');
    await press(test, 'MenuItem "Log out"');
    await test.drive("wait", 'Label value="No accounts yet. Add one to get started."');
    await test.until(
        async () => !(await test.endpoints()).some((held) => held.address === endpoint.address),
        "the server forgetting Dev's endpoint once Dev signed out",
    );
    await test.until(
        () =>
            test.page.evaluate(
                async () => !(await (await navigator.serviceWorker.ready).pushManager.getSubscription()),
            ),
        "the browser dropping its subscription once its last account signed out",
    );
}
