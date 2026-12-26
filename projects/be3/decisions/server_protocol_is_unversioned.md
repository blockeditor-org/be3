# The client-server protocol is not versioned

The protocol between peers and be-server (`be3:server`, an `#[interface]` whose
values travel in be-wasm-schema's format over be-wasm-ops frames) carries no
version. A connection starts with a greeting carrying each side's build id, and
the server closes the connection when the ids differ
(`ClientError::Incompatible`); a program with no build id is an error, not a
wildcard.

## Why

Server and clients are upgraded together from one commit, so there is no mix
of protocol versions to support; refusing a mismatched build is enough. The format gives every
field, case and method a lasting id (`schema.lock`, projects/be3/interfaces.lock), so builds
could be let differ later; what such a mix would mean (which fields a server may leave unread,
which enums open) is not decided until something needs it.
