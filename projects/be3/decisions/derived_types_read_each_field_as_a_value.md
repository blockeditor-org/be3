# Derived types read each field as a value

`#[derive(Schema)]` has one way to read a type: every field is read as a `Value`, whatever its wire
type, and handed to the field's type. A second way was measured, where the derive reads each field of
the wire type it expects straight from the bytes and falls back to the first for any other. It is
not adopted. Only the one field a document holds each value as is read so (`be_wasm_schema::decode_held`
and `decode`), which needs nothing from the types.

That read is copied into every `decode::<T>`. The modules are no larger for it (the canvas's code is
5 KB smaller of 18 MB, the database's and the shared library's within 1 KB), and without the copy in
`decode` reading the canvas's 10,000 items takes 4 ms more.

## Why

Measured in December 2026 on a canvas and a database of 10,000 items each, as wasm in Node 22 (one
tier, no compile time), loading the document and then reading every item, medians:

| | canvas | database |
|---|---|---|
| neither | 85 ms | 48 ms |
| the held field read straight | 76 ms | 43 ms |
| and every field of a derived type | 67 ms | 41 ms |

The derive's part is 9 ms and 2 ms at such a size, once as a block opens, and costs a second path
through the decoder of every type, which must refuse exactly what the first refuses, and 17 KB in
a module that uses few of them; the codecs in the apps' shared library are 3.8 MB.

What loading and reading cost was mostly elsewhere: values walked a second time, and the held field's
detour. Without those the same canvas takes 46 ms and the database 30 (in the V8 be-host ships), with
the derive as it is.

## Rejected

- The derive's second path, unless a new measurement shows reading derived messages to be what a
  person waits for.
- Loading a document without hashing its parts where its own type module just wrote them. SHA-256 is
  about 4 ms of each such load (14 % of the canvas's, 21 % of the database's), which is worth one way
  in for all bytes: nobody has to remember which were trusted.
