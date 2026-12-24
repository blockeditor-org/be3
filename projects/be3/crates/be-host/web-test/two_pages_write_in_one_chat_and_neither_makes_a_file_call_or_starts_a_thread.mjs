// The page shares no memory with the host's worker (projects/be3/decisions/the_web_page_never_waits.md): two
// pages, Dev's and Ada's, each with its own browser context and host's worker, share a chat and
// each sees what the other writes in it, which travels page to worker to server and back by
// messages alone. Neither page makes a file call or starts a thread (which would share its memory)
// as it starts or runs, and one made on the page fails at once, naming itself, rather than
// spinning. A paste the browser delivers reaches the root's dialog and the chat, once each.
export default async function (test) {
    const refusal = "the page made a file call";
    const refused = [];
    const threadRefusal = "the page started a thread";
    const threads = [];
    const watch = (page) =>
        page.on("console", (message) => {
            if (message.text().includes(refusal)) refused.push(message.text());
            if (message.text().includes(threadRefusal)) threads.push(message.text());
        });
    // Each press waits for its target first.
    const press = async (account, target, ...rest) => {
        await account.drive("wait", target);
        await account.drive("click", target, ...rest);
    };
    // Puts `text` on the browser's clipboard and presses its paste shortcut on the page: the browser
    // fires its paste event, which the page delivers to whatever has the keyboard, once.
    const paste = async (account, text) => {
        await account.context.grantPermissions(["clipboard-read", "clipboard-write"]);
        await account.page.bringToFront();
        await account.page.evaluate((text) => navigator.clipboard.writeText(text), text);
        await account.page.keyboard.press("Control+V");
    };
    const expect = (condition, what, shown) => {
        if (!condition) throw new Error(`${what}: ${JSON.stringify(shown, null, 1)}`);
    };

    // Dev's page opened again, watched from its start.
    test.context.on("page", watch);
    await test.page.close();
    await test.openPage();

    const ada = await test.account("Ada");
    watch(ada.page);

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
    // Into the root's own dialog.
    await paste(ada, link);
    await ada.drive("wait", `value="${link}"`);
    await press(ada, "#host.contacts.open");
    await ada.drive("wait", "#host.contacts.offered.accept");
    await press(ada, "#host.contacts.offered.accept");
    await ada.drive("wait", 'Label value="Dev"');
    await ada.drive("key", "Escape");
    await ada.drive("wait", "not", 'Dialog "Contacts"');
    await press(test, "#file-tree.host-menu");
    await press(test, "#host.menu.contacts");
    await test.drive("wait", 'Label value="Ada"');
    await test.drive("key", "Escape");
    await test.drive("wait", "not", 'Dialog "Contacts"');

    // Dev makes a chat, Plans, and shares it with Ada, who opens it.
    await press(test, "#file-tree.new");
    await press(test, 'MenuItem "New in My files…"');
    await test.drive("wait", "#picker.more");
    await press(test, "#picker.more");
    // The root's picker lists the types as rows that each make one.
    const chat = 'ListBoxOption "Chat" #picker.item.';
    await test.drive("wait", chat);
    await press(test, chat);
    await test.drive("wait", 'TextInput "Name" value="Chat"');
    await press(test, 'TextInput "Name" value="Chat"');
    await test.drive("key", "ctrl+a");
    await test.drive("type", "Plans");
    await test.drive("key", "Enter");
    await test.drive("wait", 'TreeItem "Plans"');
    await test.drive("wait", "#dock.editors.pin.child.editor.share");
    await press(test, "#dock.editors.pin.child.editor.share");
    await test.drive("wait", "#share.query");
    await press(test, "#share.query");
    await test.drive("wait", 'TextInput "Add contacts" focused');
    await test.drive("type", "Ada");
    await test.drive("wait", 'Button "Ada (ada@localhost)"');
    await press(test, 'Button "Ada (ada@localhost)"');
    await test.drive("wait", "#share.add");
    await press(test, "#share.add");
    await test.drive("wait", 'Label value="ada@localhost"');
    await press(test, "#share.close");
    await ada.drive("wait", 'TreeItem "Plans"');
    await press(ada, 'TreeItem "Plans"');
    await ada.drive("wait", "#chat.draft");
    await test.drive("wait", "#chat.draft");

    // Each writes, and each sees what the other wrote.
    await press(ada, "#chat.draft");
    // Into an app the root embeds.
    await paste(ada, "the draft is ready");
    await ada.drive("wait", 'value="the draft is ready"');
    await press(ada, "#chat.send");
    await test.drive("wait", "the draft is ready");
    await press(test, "#chat.draft");
    await test.drive("type", "reading it now");
    await press(test, "#chat.send");
    await ada.drive("wait", "reading it now");
    await test.drive("wait", "reading it now");
    await ada.drive("wait", "the draft is ready");

    expect(refused.length === 0, "neither page made a file call", refused);
    expect(threads.length === 0, "neither page started a thread", threads);

    // A file call made on the page fails at once, naming itself.
    const errno = await test.page.evaluate(async () => {
        const wasi = await import(new URL("wasi.js", document.baseURI).href);
        return wasi.path_open(3, 0, 0, 0, 0, 0n, 0n, 0, 0);
    });
    expect(errno !== 0, "a file call on the page fails", errno);
    await test.until(() => refused.length > 0, "the page saying it refused a file call");
    expect(
        refused.length === 1 && refused[0].includes("path_open"),
        "the page names the file call it refused, once",
        refused,
    );

    // A thread started on the page fails at once, saying so.
    const spawned = await test.page.evaluate(async () => {
        const threads = await import(new URL("threads.js", document.baseURI).href);
        return threads["thread-spawn"](0);
    });
    expect(spawned < 0, "a thread started on the page fails", spawned);
    await test.until(() => threads.length > 0, "the page saying it refused a thread");
    expect(threads.length === 1, "the page refuses the thread once", threads);
}
