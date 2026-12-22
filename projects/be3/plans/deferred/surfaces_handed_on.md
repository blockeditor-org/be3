# An app hands a region of its view to an instance it spawned

Depends on: none. The decision is
projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "A surface is held,
narrowed and handed on"; no app needs it yet.

An app can spawn an instance (`be3:sandbox`), but not one that draws: the root shows only the
editors of the instances it spawned itself. An app that wants another module drawn within its view
would copy its pixels or relay its frames.

## Design

The surface (screens, frames, presents, input) becomes an interface the side that draws asks and the
side that shows it only answers, as an editor's content is: the app reads its screens, its input and
"draw now" from watches, and presents by a call. `Grant::Sibling` may then name the spawner's own
spawner as what serves it:

- the app grants its child that, and places it as it places a child block: a `child-content` that
  names the grant, at a region of the app's view;
- the root opens its end and serves the child directly. It paces it, routes it the input that falls
  in the region, and names its textures in the layer list by a handle of the root's own. No frame
  crosses the app;
- taking back the app's surface, or the app stopping, takes the child's.

Why the root may only answer: all a guest is granted shares its one connection, on which only the
guest and its spawner start ops. A third side that started some would number them as its spawner
does.

Costs:

- the frame loop of every app changes shape (be-sdk, be-sdk-app-host, be-sdk-api's PROTOCOL.md);
- on the web the page has to hand a canvas to a worker's worker;
- a frame may cost more than it does. The design adds no round trip, but measure one before and
  after.

Rejected: a second kind of link between instances, on which both ends start calls. It leaves the
frame loop as it is, and gives the sandbox two ways to join two instances.

## Steps

1. **The surface as an interface the root only answers.** Every app's frame loop reads it. Done
   when: no call of the surface is started by the root, and a frame costs what it did.
2. **A region handed on.** Done when: an app shows what a child it spawned draws, with input reaching
   the child, natively and on the page, with a test in be-wasm-capabilities-testing's `checks`.
   Touches be-wasm-sandbox-api, be-wasm-sandbox-host, be-lib-layers, be-sdk-root, be-sdk-app-host
   and be-sdk.
