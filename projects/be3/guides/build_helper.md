# The build helper

projects/be3/crates/be-tool-build-helper is the service that builds be-host's Android app at any commit
on a branch of the repository, for be-launcher (projects/be3/guides/running/android.md, The launcher). It
runs `./scripts/buck` in a checkout of its own on the build server, one build at a time, signs
the APK with CI's key and uploads it to the be3-ci Bunny zone, which phones download it from. CI
publishes no APK this way: projects/be3/decisions/builds_to_try_come_from_the_build_service.md.

- `POST /builds/COMMIT` asks for a build and answers its status: `queued` with how many are ahead
  (`position`), `running`, `succeeded` with the `manifest`, or `failed` with the `error`. A build
  that is there or on its way is not begun again; a failed one is.
- `GET /builds/COMMIT?from=N` answers the same and the build's log after byte N. While nothing is
  new it waits up to 25 s, so whoever asks again after each answer hears of everything at once
  and nothing is polled. 404 is a build that nobody asked for since the service started.
- 422 is a commit that is never built, with the reason. It is on no branch of the repository: its
  branch is gone, or it is a fork's, whose code would run with the service's keys. Or it is from
  before 18 December 2026, when the targets that the service builds were first there.
- 503 is a question that may be answered later, as when the repository could not be read.
- projects/be3/crates/be-tool-build-helper-protocol holds these types and the published paths, for the
  service, the launcher and be-tool-replay: `builds/COMMIT.json` names the APK by its SHA-256
  and size, and the APK is `files/SHA256`.

The zone keeps the 20 builds last asked for, about 200 MB each; after an upload the service deletes
the rest. One that is gone is built again when it is asked for, mostly out of the build server's
cache: about two minutes where CI built the commit already. Nothing else in the zone is touched
(the bootstrap's releases are there too), and nor are deployments.

After each build it stops buck2's daemon, so between builds it only waits for a request. A build that
takes more than an hour is stopped and fails. Only a failed build's log can be read afterwards, until the
service starts again.

## Hosting it

`build-helper.service` (projects/monorepo/servers/build/default.nix) runs it on the build server behind that server's
Caddy at https://nl.be3.pfg.pw/builds/, which lets a request through with
`Authorization: Bearer NL_BUILDS_TOKEN`, a key for this path alone. The server makes it when it first
starts, in `/var/lib/nl-secrets/caddy.env`. The launcher asks for it once.

- **Two files a person puts there once**, in `/var/lib/nl-secrets`, readable by root alone: `build-helper.env`
  with `BUNNY_STORAGE_KEY=` and the be3-ci zone's password, and `ci-keystore.base64`, the
  value of CI's `ANDROID_CI_KEYSTORE_BASE64`. The unit does not start without them:
  `systemctl start build-helper` after adding them.
- **Whoever can push a branch has its keys**: the zone's, CI's keystore and the build server's token. A
  build runs the branch's own `./scripts/buck` as the service's user, as a workflow on that branch
  could. Neither of the first two may open anything that is deployed: the deployed files are in another zone with
  another key, the deployed apps are signed with the release keystore, and the API server takes neither. In the be3-ci zone the bootstrap is checked against its
  pin. Never put another key within this service's reach.
- **It gives way to the cache**: the unit has at most 8 GB of memory, the least share of processor and disk, and is
  the first to be killed when memory runs out, which fails the build.
- **Disk** (`Limits` in `host.rs`): a build begins only with 25 GB free, after deleting what earlier ones left,
  and is stopped below 12. Between builds `/var/lib/build-helper` holds up to 8 GB of `buck-out` and `target`,
  a clone that is made again when git's part of it is over 3 GB, and one signed APK.
- **Deploying a change**: the server runs the binary that third-party/dependencies.lock.json pins, not the source
  beside it, so a change to be-tool-build-helper, or to a crate it is built from, is not deployed until its
  binary is built and pinned again, in the same pull request:

  ```
  ./scripts/buck build -m release //projects/be3/crates/be-tool-build-helper:bin --out target/build-helper
  # Give build-helper the day as its version in third-party/dependencies.json.
  ./scripts/deps pin build-helper "" target/build-helper
  ```

  (projects/monorepo/guides/dependencies.md). Then deploy the server (projects/monorepo/guides/servers.md), which restarts the
  service: a build under way is lost, and the launcher asks for it again.
- `journalctl -u build-helper` has what the service says; a build's log is what `GET` answers.
