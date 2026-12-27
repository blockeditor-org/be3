# An app whose pictures don't fit in a refresh shows each one refresh late

A root's frame waits for the picture it asks an app for. Once three of an app's last 16 came too late for that, each frame shows the picture asked for in the frame before and doesn't wait for the one it asks for, until the app rests. It holds for each app alone, and never for one a pen's tip is down on. A frame that waited for an earlier picture asks for the next in the same frame, whether the app fits or not.

## Why

- On a phone at 120 Hz a scrolled page took 5.6 ms at the median and 8.4 at the 95th percentile, where a frame could wait 4 to 5. Only one frame in seven showed its own picture, and in about half of the refreshes the page stood still or leapt.
- A model of the schedule, given the steps as they were recorded, had 41 % of the refreshes uneven before and 5 % with this. A touch showed 0.7 ms later on average.
- An animation that never ends (a game, a video) stays a refresh late once it was late, even if its pictures come to fit. That costs one refresh of delay and no smoothness.
- A person sees uneven movement far sooner than an even delay of one refresh.

## Rejected

- Going back while the app moves, once enough pictures in a row came with room to spare: a native root is stepped only within its frames, so it hears a picture done between two of them as the next begins and can't tell a fast app from a slow one. The host would have to stamp each.
- Keeping a late app's picture that comes in its own frame for the next: the host shows what an app presented once it took it, so it would have to hold back textures. The next frame waits for its own picture instead.

Each alone, in the same model:

- Asking the app before the root's own step (44 % uneven): the app was asked 0.4 ms into the frame already.
- A deadline from the median or the 75th percentile of the host's own work rather than its longest (44 and 43 %): more pictures come in time, so in time and late alternate more often.
- Scrolling by whole pixels so that more is copied (41 %): painting less saves the GPU work, but hardly any of the app's time.
- Always showing the picture before: apps that fit would answer a key or a pen a refresh later for nothing.
