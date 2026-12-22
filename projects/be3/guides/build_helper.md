# The build helper

projects/be3/crates/be-tool-build-helper builds named products of a commit on request, on one long-lived host
whose `buck-out` persists, and uploads them to the be3-ci Bunny zone, so devices download from
the CDN and the build server's outputs are downloaded once. be-launcher asks it for APKs and
native builds. Its doc comments (`Host`, `Builds`) cover the rules.

- `POST /build/products/PRODUCT/COMMIT` asks for a build and answers its status as JSON
  (`queued` with `position`, `running`, `succeeded` with `manifest`, `failed` with `error`); `GET`
  reads it without asking. A product, commit or build it does not know answers 404, and a commit
  it will not build 422, each with only an `error`. `GET .../log?from=N` streams the build's log
  from byte N. projects/be3/crates/be-tool-build-helper-protocol holds these types, the products and the
  published manifest, for the helper and be-launcher both.
- Products: `android` and `launcher-android`
  (`:android-dist`, signed with CI's key), and `native-PLATFORM` and `beui-demo-PLATFORM`, release
  builds for the six Linux, macOS and Windows platforms.
- Only commits on a branch of the repository are built (422 otherwise), so a fork's code never
  runs on workers that see credentials.

## Hosting it

It checks no credentials, so it listens on localhost behind the API host's Caddy, which routes
`/build/*` to it after the gateway's check (projects/be3/guides/hosting.md). Build it with
`./scripts/buck build --show-output //projects/be3/crates/be-tool-build-helper:bin` and run it as a service with `git` and
what `./scripts/buck` needs:

```
BUNNY_STORAGE_KEY=... be-tool-build-helper --checkout /srv/build-helper/checkout \
  --state /srv/build-helper/state --keystore /srv/build-helper/ci-keystore.base64 \
  [--addr 127.0.0.1:9091] [--public https://be3-ci.b-cdn.net] [--max-buck-out-gb 40]
```

- `--checkout` is a clone used only by the helper, which cleans it before each build; the build
  server's token goes in its root as `.nl-token` or in the service's environment as `BE3_NL_TOKEN`.
- `--state` holds logs, manifests, upload records and signed APKs.
- `--keystore` is CI's Android keystore (JKS/PKCS12 or base64 of one, password `android`). Keep it
  outside the checkout. Without it Android builds fail; replacing it means devices must uninstall
  before updating (projects/be3/guides/running/android.md).
- Without `BUNNY_STORAGE_KEY` nothing is uploaded; the log says what would be.
- Past `--max-buck-out-gb` after a build, it runs `./scripts/buck clean`.
- Deploy order: its 404 and 422 answers are the protocol crate's `Refusal` (`{"error"?}`), which
  replaced `{"state":"unknown"}` and `{"state":"refused"}`. A be-launcher built before that shows a
  generic error for them until it updates; nothing else breaks, so the helper can be deployed
  first.
