# Under a root, the root keeps the camera of the editors it shows with a frame of their own

decisions/pan_and_zoom_camera_belongs_to_the_host.md gives a pan-and-zoom editor's camera to its host. Under a root (plans/host_as_platform_adapter.md, The root guest), the root plays the host's part for the editors it shows: an editor with a frame of its own (a canvas in a tab, or a joined dock's tab holding its content) is shown through a camera of the root's (be-sdk-root's `camera`). The editor's moves (`shell-message.change-view`) reach the root, which reads its apps' shell messages already; the gestures over its content (the wheel, Ctrl and the wheel, a pinch, a middle or Space drag, a `pan-drag`) are the root's and never reach the editor; and the root keeps a declared fit followed until something moves the camera, remembered per block while it runs. A gesture is the camera's only over its content less the editor's floating chrome, as be-host's gesture area is, and it follows the editor's `capabilities.pan`; a `pan-drag` cancels the press the editor held before the camera pans with it. Each change asks for the editor's screens with its view and the camera's scale (`screen-request.view-frame`), as the root asks for those of a child placed by a parent, and as be-host asks for its own editors'.

## Why

- The root, not be-host, routes the window's input over its layers, so only the root can take a gesture over an editor's content before the editor hears it, as be-host's camera does with beui's gesture areas.
- The root knows where the content shows: the screen it asked for and the content insets its frame report gives.
- Keeping the camera beside the router keeps the app protocol free of any GUI framework: the root says only a rect and a scale, which any framework's root can work out.

## Rejected

- Keeping the camera in be-host and handing it the root's gestures through a new call: every gesture would cross to the host and back before the editor saw its view, a frame or more late, and the host would need the root's layers to tell content from chrome.
- Letting the editor see the gestures and pan itself: an editor never keeps a camera of its own (the decision above), and a card on a canvas would pan itself and the canvas both.
