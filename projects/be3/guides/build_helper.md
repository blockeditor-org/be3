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
- A commit on no branch of the repository answers 422. That is a fork's pull request: its code
  would run with the build server's token.
- projects/be3/crates/be-tool-build-helper-protocol holds these types and the published paths, for the
  service, the launcher and be-tool-replay: `builds/COMMIT.json` names the APK by its SHA-256
  and size, and the APK is `files/SHA256`.

The zone keeps the 20 builds last asked for, about 200 MB each; after an upload the service deletes
the rest. One that is gone is built again when it is asked for, mostly out of the build server's
cache: under a minute where CI built the commit already. Nothing else in the zone is touched
(the bootstrap's releases are there too), and nor are deployments.

After each build it stops buck2's daemon, so between builds it only waits for a request, and past
`--max-buck-out-gb` it empties `buck-out`. Its log is kept only while it runs.

## Hosting it

`build-helper.service` (projects/monorepo/servers/build/default.nix) runs it on the build server behind that server's
Caddy at https://nl.be3.pfg.pw/builds/, which lets a request through with
`Authorization: Bearer NL_BUILDS_TOKEN`, a key for this path alone. The server makes it when it first
starts, in `/var/lib/nl-secrets/caddy.env`. The launcher asks for it once.

- **Two files a person puts there once**, in `/var/lib/nl-secrets`, readable by root alone: `build-helper.env`
  with `BUNNY_STORAGE_KEY=` and the be3-ci zone's password, and `ci-keystore.base64`, the
  value of CI's `ANDROID_CI_KEYSTORE_BASE64`. The unit does not start without them:
  `systemctl start build-helper` after adding them.
- **What a build sees**: the build server's token, as every client does, and not the zone's key.
  Whoever can push a branch can run code as the service's user, and is trusted with that.
- **Disk**: `/var/lib/build-helper` holds a clone without old files' contents, the checked out files, up to 8 GB of
  `buck-out` between builds and one signed APK.
- **Deploying a change**: `./scripts/buck build -m release //projects/be3/crates/be-tool-build-helper:bin --out target/build-helper`,
  give `build-helper` the day as its version in third-party/dependencies.json, `./scripts/deps pin build-helper "" target/build-helper`
  (projects/monorepo/guides/dependencies.md), and deploy the server (projects/monorepo/guides/servers.md).
- `journalctl -u build-helper` has what the service says; a build's log is what `GET` answers.
