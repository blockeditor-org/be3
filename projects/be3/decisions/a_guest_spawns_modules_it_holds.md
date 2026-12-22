# A guest spawns modules it holds

A guest spawns a module, never an app: be-host knows one module, the root it is started with
(`--root=MODULE`, a file shipped with it; be-root unless named), and the libraries that one links.
`be3:sandbox`'s `module` is one the guest compiled from bytes, or one it was given by a name: a file
shipped with the host, for the root, or what its spawner handed it (`SandboxGrant::modules`), for
any other. Whether an instance is a pure guest is its config's to say (`config.pure`), not its
module's, and a module from bytes may be granted what any other is.

- **What the apps are is the root's.** The host reads the root the files shipped beside it, by path
  (`be3:root`'s `host.read-file`), and knows nothing of what they are. The root reads `apps.json`
  and the manifests (be-sdk-root's `staged`), names each app's module, hands an app its workers and
  the block stack the type modules, and reads what the About dialog says of the build. Where an
  app's files lie is be-sdk-manifest's `staged`, which `be`, whose host components run natively,
  reads them by too (be-host-staged).
- **A root is any module.** It has no flag and be-host checks none: one that is no root is refused
  as it links or starts. be-root, the block stack's instance and a test's root are staged as
  modules (be-tool-package's `--module`), with no manifest: an app is one that declares an editor
  or a block type, and a manifest that declares neither is reported as one that does not parse is.
- **A name stands for bytes the host reads itself.** The instance's host reads the module and its
  libraries, by hash once per process natively. On the web the name is a URL, which the instance's
  own worker fetches and compiles with `compileStreaming`: nothing of it crosses the page's thread,
  and the browser keeps its compiled code from one visit to the next. A module from bytes
  is compiled once, asynchronously, where its guest asked, and each worker is posted the
  `WebAssembly.Module`, which browsers share rather than copy.
- **Libraries are the host's to find.** A module names them by hash and the host reads them from the
  files shipped with it, whichever module names them, and refuses one whose bytes do not hash to its
  name. So a module compiled from bytes may link the shipped libraries, and nobody hands libraries
  about.
- **The native host trims libraries as it loads them**, to the names `library-imports.txt` lists,
  which the build's stage writes from the modules it staged: V8 makes an object for every export of
  every instance, and the base library exports tens of thousands. A shipped module's imports are
  all in the list, so all share one compile of a library. One from bytes that needs a name outside
  it links too, against a compile of its own with that name kept. The web, which never trimmed,
  still does not.

## Why

- The host is the platform and be-root the app (projects/be3/plans/host_as_platform_adapter.md): a
  host that finds apps and reads manifests is one that runs only be3's.
- One kind of source is one path to load, cap, grant and test. A download, a generator or a file
  gives bytes, and what runs them asks for no loader the host plugs in.

## What it costs

Nothing measurable against the host that found and read the apps itself, release builds in the dev
workspace (December 2026):

- Natively, 11 restarts each: settled at a median of 4.9 s (4.8 s before), 795 MB of anonymous
  memory once settled (800 MB before) and a peak of 1060 MB (as before), for 8.6 to 10.1 s of CPU.
- On the web, 13 reloads each, side by side: 8 s to settle alone and 22 s with both pages at once,
  as before; the renderer and its workers held 449 to 482 MB (450 to 496 MB before). The compile
  cache and the page's own thread were not measured apart.

## Rejected

- **Only bytes**: the root reading each app's module and compiling it. Every module (the largest
  tens of megabytes) would be copied into a guest's memory and out again, on the web on the page's
  thread, and `WebAssembly.compile` of bytes gets no code cache, so a second visit would compile
  everything again.
- **Handing a guest the libraries it links**, compiled as modules are: nobody ships a library of
  their own yet, and each guest would hold and pass on hashes the module already names.
- **Trimming libraries in the build**: the bytes would no longer hash to the name every module
  links by, and the test hosts, which share one set of libraries, would each stage their own.
- **The host reading every module it might run for what it imports** as it starts: it costs a read
  and a parse of each, where one short list, written once, says the same.
- **A `"root": true` flag** in the manifest, or a package kind of its own: both have the host read a
  manifest to refuse what fails to start anyway.
