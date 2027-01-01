# What every server shares (projects/monorepo/guides/servers.md): `module`, which every configuration imports, `caddyAdmin`, and
# `answers`, `disk`, `gate` and `caddyfile`, which a server calls with what is its own.
{
  # Key-only SSH for the people and agents that run the servers, a firewall with nothing open but SSH (each server
  # opens what it serves), and Nix kept tidy.
  module = { ... }: {
    services.openssh = {
      enable = true;
      settings = {
        PasswordAuthentication = false;
        KbdInteractiveAuthentication = false;
        PermitRootLogin = "prohibit-password";
      };
    };
    users.users.root.openssh.authorizedKeys.keys = [
      # The owner's.
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAFruBc37QZjoxbCS7qNh5vrO5rCEtpbCZ9SXZBzAHjf"
      # CI deploy key: the Deploy workflow's (.github/workflows/deploy.yml, projects/be3/guides/hosting.md, Keys), a key of its
      # own whose private half is the deploy environment's BE3_DEPLOY_SSH_KEY.
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAuZBb+3svCn9j92fDRSKHT8lWwA7Qi6C/wYyOluCZqb deploy_be3"
    ];

    networking.firewall = {
      enable = true;
      allowedTCPPorts = [ 22 ];
    };

    nix = {
      settings.experimental-features = [ "nix-command" "flakes" ];
      gc = {
        automatic = true;
        dates = "weekly";
        options = "--delete-older-than 30d";
      };
    };

    time.timeZone = "UTC";
  };

  # The server's own disk, which nixos-anywhere partitions when it installs: `id` is its name under /dev/disk/by-id.
  # An attached volume is never touched by this.
  disk = id: {
    disko.devices.disk.main = {
      type = "disk";
      device = "/dev/disk/by-id/${id}";
      content = {
        type = "gpt";
        partitions = {
          # GRUB's partition for booting by BIOS, which Hetzner's cloud servers may boot by, and the ESP for UEFI.
          bios = {
            size = "1M";
            type = "EF02";
          };
          esp = {
            size = "512M";
            type = "EF00";
            content = {
              type = "filesystem";
              format = "vfat";
              mountpoint = "/boot";
              mountOptions = [ "umask=0077" ];
            };
          };
          root = {
            size = "100%";
            content = {
              type = "filesystem";
              format = "ext4";
              mountpoint = "/";
            };
          };
        };
      };
    };
  };

  # Where every Caddyfile's `admin` is: a directory that only Caddy's user can enter. Whoever reaches that socket can
  # change what Caddy serves and read its certificates' keys, and Caddy's own default is a port that every process can.
  caddyAdmin = {
    RuntimeDirectory = "caddy";
    RuntimeDirectoryMode = "0700";
  };

  # What makes a service count as started only once it answers at `url`, however long it takes to bring its data up to
  # date: a switch to one that stops instead, as when it refuses its data, fails, and is undone.
  answers = pkgs: url: {
    ExecStartPost = pkgs.writeShellScript "answers" ''
      until ${pkgs.curl}/bin/curl -s -m 20 -o /dev/null ${url}; do
        kill -0 "$MAINPID" || exit 1
        sleep 1
      done
    '';
    TimeoutStartSec = "30min";
  };

  # `file`, a server's Caddyfile, once the Caddy it runs takes it with the `variables` it reads as it is loaded
  # ({$NAME}): a mistake in it fails the build, and never takes down the only way in to a server.
  caddyfile = pkgs: variables: file:
    pkgs.runCommand "Caddyfile" (variables // { nativeBuildInputs = [ pkgs.caddy ]; }) ''
      HOME=$TMPDIR caddy validate --adapter caddyfile --config ${file}
      cp ${file} $out
    '';

  # A directory holding gate.html, the only page a server's Caddyfile serves to a browser without its secret: it
  # stores what is typed into `field` as the cookie Caddy checks, then runs `next`, lines of JavaScript that go on.
  # `about` is the page's own comment, as lines: what the secret is and where the page goes.
  gate = pkgs: { name, title, about, field, label, button, cookie, next }:
    pkgs.writeTextFile {
      inherit name;
      destination = "/gate.html";
      text = ''
        <!doctype html>
        <html lang="en">
        <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta name="robots" content="noindex">
        <title>${title}</title>
        <style>
          :root { color-scheme: light dark; }
          body { font: 16px/1.5 system-ui, sans-serif; margin: 0; padding: 16px; display: grid; place-items: center; min-height: 80vh; }
          form { display: grid; gap: 12px; width: min(100%, 360px); }
          input, button { font: inherit; padding: 8px 10px; }
        </style>
        </head>
        <body>
        <!-- ${builtins.concatStringsSep "\n     " about} -->
        <form id="gate">
          <label for="${field}">${label}</label>
          <input id="${field}" type="password" autocomplete="current-password" required autofocus>
          <button type="submit">${button}</button>
        </form>
        <script>
          document.getElementById("gate").addEventListener("submit", (event) => {
            event.preventDefault();
            const ${field} = document.getElementById("${field}").value.trim();
            document.cookie = "${cookie}=" + encodeURIComponent(${field}) + "; Path=/; Max-Age=31536000; Secure; SameSite=Lax";
            ${builtins.concatStringsSep "\n    " next}
          });
        </script>
        </body>
        </html>
      '';
    };
}
