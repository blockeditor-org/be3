# Builds to try come from the build service, not from CI

be-launcher installs main's and pull requests' apps from the build helper on the build server
(projects/be3/guides/build_helper.md), which builds a commit when it is asked for.

## Why

The service builds any commit on a branch: main's older ones, a pull request's earlier ones, a branch
with no pull request. CI only has builds of the commits that it ran on.

## Rejected

- **CI publishes its signed APKs to the CDN.** It already builds and signs one per pull request and
  push to main, and no service would have to run. It was done that way before the service, and offered
  only what CI had built.
