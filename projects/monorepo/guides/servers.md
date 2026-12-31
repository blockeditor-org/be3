# Servers

`projects/monorepo/servers/` is a Nix flake with a NixOS configuration for each server: everything on the machine (packages, systemd
units, Caddy, the firewall, users and SSH keys) is built from it, and a deploy replaces whatever was there. The
machine keeps only data: on its attached volume, or on its own disk where it has none. Changing a server is changing
its configuration here and deploying it; nothing is changed by hand on the machine, which the next deploy would undo.

| Configuration | Machine | What it runs |
| --- | --- | --- |
| `api` (`projects/monorepo/servers/api`) | `api.be3.pfg.pw`: Hetzner CX23, Helsinki, `65.21.242.138` and `2a01:4f9:c01d:9e6::1`, a 100 GB volume at `/mnt/data` | be-server behind Caddy's gateway (projects/be3/guides/hosting.md) |
| `build` (`projects/monorepo/servers/build`) | `nl.be3.pfg.pw`: Hetzner CPX62, Helsinki, `95.216.205.46` and `2a01:4f9:c015:fbaf::1`, no volume: the cache, the dashboard's history and Caddy's tokens are under `/var/lib` | Buildbarn, Caddy and the dashboard (projects/monorepo/guides/build_server.md), and the build helper (projects/be3/guides/build_helper.md) |

`projects/monorepo/servers/common.nix` is what every server has and shares. Its `module`, which every configuration imports, is key-only
SSH as root for the keys it lists, a firewall with only SSH open (each server opens what it serves) and a weekly Nix
garbage collection. Its `disk` is the partitioning of a server's own disk, given the disk's id, and its `gate` is the
page Caddy serves a browser without the server's secret, which sets the cookie Caddy checks, given its labels, the
cookie's name and where it goes next. Its `caddyfile` is a server's Caddyfile once the Caddy it runs validates it, so
a mistake there fails the build and never reaches the server. Each Caddyfile puts Caddy's `admin` on
`/run/caddy/admin.sock`, in the directory that `caddyAdmin` makes for Caddy alone: who reaches it can change what is
served, and Caddy's default is a port open to every process. `systemctl reload caddy` goes through it, and `caddy`
commands by hand need `--address unix//run/caddy/admin.sock`.

Outside the configuration, in Hetzner's console: each server's firewall allows inbound TCP 22, 80 and 443, UDP 443
and ICMP, and the DNS records name its addresses.

## Deploying a change

A switch to the configuration is the whole of an update; nothing is done by hand.

`api` runs the be-server that `./scripts/deploy`, which the Deploy workflow runs, puts in `api/be-server/` of the copy
it switches the server to (projects/be3/guides/hosting.md, Deploying). Without it the configuration doesn't evaluate.
be-server alone is asked whether it answers: a change to the firewall, the network or SSH that shuts everyone out is
undone in Hetzner's console, by picking the last generation that worked in GRUB.

`build`, from any machine with Nix (flakes enabled) and an SSH key `common.nix` lists:

```
nix run nixpkgs#nixos-rebuild -- switch --flake ./projects/monorepo/servers#build --target-host root@nl.be3.pfg.pw
```

It builds the system here, copies it over and switches to it; `--build-host root@nl.be3.pfg.pw` builds there
instead. A bad switch is undone on the machine with `nixos-rebuild switch --rollback --no-reexec`, which goes to the generation
numbered before, or by picking one in GRUB; `nixos-rebuild list-generations` names them. `nix flake update --flake ./projects/monorepo/servers` moves nixpkgs forward.

Without Nix, the server builds a copy of the source (HEAD's):

```
git archive HEAD projects/monorepo third-party/dependencies.lock.json | ssh root@nl.be3.pfg.pw \
  'rm -rf /root/config && mkdir /root/config && tar x -C /root/config &&
   nixos-rebuild switch --flake "path:/root/config?dir=projects/monorepo/servers#build"'
```

A change is checked short of deploying by evaluating it, such as
`nix eval .#nixosConfigurations.build.config.system.build.toplevel.drvPath` in `projects/monorepo/servers/`, and comparing what it
names before and after (`nix derivation show -r`). In a git worktree Nix cannot read the git objects, so evaluate a
copy of the repository as `path:COPY?dir=projects/monorepo/servers#...` instead; a plain `path:` of projects/monorepo/servers/ alone leaves out
third-party/dependencies.lock.json, which names the build server's programs.

## A new machine

nixos-anywhere installs a configuration over SSH onto a server running any Linux, partitioning its own disk as the
configuration's call to `common.disk` says (never the volume) and keeping its SSH host keys:

```
nix run github:nix-community/nixos-anywhere/1.13.0 -- --flake ./projects/monorepo/servers#api \
  --target-host root@ADDRESS --copy-host-keys
```

`api` needs `be-server` and its `build-info.json` in `projects/monorepo/servers/api/be-server/` first. Give the configuration the new machine's disk and volume ids (`ls -l /dev/disk/by-id`) and IPv6 address first.
nixos-anywhere boots an installer with kexec, which Ubuntu 26.04's kernel refused through `kexec_file_load`
("Address not available"). Then edit `/root/kexec/kexec/run` on the machine to pass `--kexec-syscall` rather than
`--kexec-syscall-auto`, run it there, wait for the installer's SSH, and finish with
`--phases disko,install,reboot`.
