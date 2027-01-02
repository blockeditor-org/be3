# Edits are committed though the server went silent

Depends on: none.

An edit whose answer never came is sealed on this device like one made offline
(projects/be3/decisions/a_merge_base_replays_the_shared_entries.md), once the connection is known to be
gone. What is left is when it is taken for gone: until then such edits are on the device's disk
(`OpenEdits`), but in formats that are not frozen, so an update that changes them loses them.

1. **An app that closes or goes to the background commits what it holds, with a server gone silent
   too.**

   A connection takes up to 25 seconds to find that its server is gone after something was sent
   (`ANSWER_WAIT`, `PONG_WAIT`), and 35 on a quiet line; only then does every open block go on in a
   session of this device's own and seal (`Replicas::disconnected`). An app that closes or is hidden
   before that leaves the edits the server had yet to order in `OpenEdits` and in no commit. So a flush
   whose edits the server has not ordered within a limit of its own takes the connection for gone
   there and then, as the worker does one that closed: each block seals here, and coming back
   reconnects. The limit is in the worker, as the page's (`FLUSH_TIMEOUT`, 5 s) only ends the page's
   wait; it is shorter than what Android leaves a stopped app, which is to be looked up. A flush on a
   connection that answers changes nothing. A hidden tab on the web has the same limit, and a browser
   that ends it sooner leaves what it leaves today.

   Tests: `going_to_the_background_is_done_once_the_device_holds_what_was_edited_whatever_the_server_does`
   holds today that the device has the edit; one beside it holds that a commit does, read with no
   journal and no kept edits. The server had taken the edit, or had not, or takes it late: it counts
   once when back online. Coming back to the foreground at once, with the server well, neither loses
   nor doubles anything.

2. **A server that answers pings and never orders an edit** is taken for gone by nothing today, as what
   changes something is never asked twice. Once an edit in doubt is sealed here and counts once, a
   submission unanswered for a minute may take the connection for gone too. Settle whether a server
   that is only slow is told apart by `Server::caught_up`, as a read is; if not, leave this out and say
   why in guides/blocks/client.md.
