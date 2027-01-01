# nl.be3.pfg.pw: the build server (projects/monorepo/guides/build_server.md, projects/monorepo/guides/servers.md), on a Hetzner CPX62 in Helsinki.
#
# re-storage (projects/monorepo/crates/be-tool-re-storage) is the cache and the front end, which passes executions on to Buildbarn
# (buildbarn.nix): bb-scheduler; bb-worker, which takes them from the scheduler; and bb-runner, which runs each inside
# the image projects/monorepo/buck/tools/defs.bzl's worker_properties() names, so actions run there exactly as they would anywhere else. Caddy
# (Caddyfile) is the only way in from outside; `re-storage tunnel` carries the calls of clients behind a slow
# proxy; the build helper builds be-host's Android app on request for be-launcher; and the dashboard (dashboard/) is node_exporter, Prometheus, nl-stats.py and Grafana. Everything is on the
# server's own disk: the cache, the dashboard's history and Caddy's tokens.
{ modulesPath, pkgs, ... }:
let
  host = "nl.be3.pfg.pw";
  secrets = "/var/lib/nl-secrets";

  # The image actions run in: projects/monorepo/buck/tools/defs.bzl worker_properties() and the worker's platform (buildbarn.nix).
  actionImage = "docker.io/library/buildpack-deps@sha256:2607512c685336a441eba9719ab17da07137ab3178ae8b7118dfe1dff7991549";
  prometheusImage = "docker.io/prom/prometheus@sha256:fa3302279710be2f21a8301ec17a8b4f2301fd829bd113839b3b6b02b6f191a2"; # v3.15.1
  grafanaImage = "docker.io/grafana/grafana@sha256:9b031995a5483a44f80a5dd214a70cecb31448b42d765b44d3756e17b855775f"; # 13.0.13

  # Buildbarn's releases of October 2026, the last before its CAS stores blobs as chunks, which re-storage does not.
  bbSchedulerImage = "ghcr.io/buildbarn/bb-scheduler@sha256:a32a18f2f426136dd0ed8fd8ce976ab1b8dbe369574787bfb09e67200146d59d"; # 20261022T081640Z-1fbffdc
  bbWorkerImage = "ghcr.io/buildbarn/bb-worker@sha256:d5c42431fadbb8932c2fe058a216a5100819d4738b32ee53fd4659f3927c0e58"; # 20261022T081640Z-1fbffdc
  bbRunnerInstallerImage = "ghcr.io/buildbarn/bb-runner-installer@sha256:fc2cd75a198276ae285b415752ed9ad85c37f4ca77eeeebc1bc775b0dcd7cbf0"; # 20261022T081640Z-1fbffdc
  buildbarn = import ./buildbarn.nix { inherit pkgs actionImage; };
  # The worker's files and actions' directories (worker/), and bb_runner (runner/).
  bbData = "/var/lib/buildbarn";

  # A program buck2 built, by its pin (projects/monorepo/guides/build_server.md, Deploying). It is built for any Linux,
  # so it runs through nix-ld, whose libraries nixLd names.
  pinned = name:
    let
      pins = builtins.fromJSON (builtins.readFile ../../../../third-party/dependencies.lock.json);
      inherit (pins.${name}.files."") sha256;
      program = pkgs.fetchurl {
        inherit name sha256;
        url = "https://be-deps.b-cdn.net/${sha256}";
      };
    in
    pkgs.runCommand name { } "install -D -m 0755 ${program} $out/bin/${name}";
  nixLd = "/run/current-system/sw/share/nix-ld/lib";
  # The cache and the front end (projects/monorepo/crates/be-tool-re-storage).
  re-storage = pinned "re-storage";
  # What builds be-host's Android app at a commit (projects/be3/guides/build_helper.md).
  build-helper = pinned "build-helper";
  builds = "/var/lib/build-helper";

  common = import ../common.nix;
  storageMetrics = "127.0.0.1:9980";
  # The dashboard token's page, which goes on to the dashboard.
  site = common.gate pkgs {
    name = "nl-gate";
    title = "Build server";
    about = [
      "The only page nl.be3.pfg.pw serves without a token (Caddyfile): it stores the dashboard token as the cookie"
      "Caddy checks. JavaScript can set only a cookie it can also read, which is enough here."
    ];
    field = "token";
    label = "Dashboard token";
    button = "Open the dashboard";
    cookie = "be3_dash";
    next = [ "location.href = \"/\";" ];
  };

  # Grafana's SQLite data source, for nl-stats.py's records of builds (grafana-datasources.yaml).
  sqlitePlugin = pkgs.runCommand "frser-sqlite-datasource-4.0.6" {
    src = pkgs.fetchurl {
      url = "https://grafana.com/api/plugins/frser-sqlite-datasource/versions/4.0.6/download";
      name = "frser-sqlite-datasource-4.0.6.zip";
      hash = "sha256-5c4jVN0mupvqVrN/ntQFDMkXpGuFigoZHhyv2jgr8Yo="; # grafana.com's published digest
    };
    nativeBuildInputs = [ pkgs.unzip ];
  } "mkdir $out && unzip -q $src -d $out && chmod 0755 $out/frser-sqlite-datasource/gpx_*";

  grafanaProvisioning = pkgs.runCommand "nl-grafana-provisioning" { } ''
    mkdir -p $out/datasources $out/dashboards $out/plugins $out/alerting
    cp ${./dashboard/grafana-datasources.yaml} $out/datasources/grafana-datasources.yaml
    cp ${./dashboard/grafana-dashboards.yaml} $out/dashboards/grafana-dashboards.yaml
  '';
  grafanaDashboards = pkgs.runCommand "nl-grafana-dashboards" { } ''
    mkdir $out && cp ${./dashboard/build-server.json} $out/build-server.json
  '';

  # A container run by systemd as `docker run --rm` on the host's network, stopped with the unit.
  container = { description, name, args, after ? [ ], requires ? [ ], stopTimeout ? 10 }: {
    inherit description;
    after = [ "network-online.target" "docker.service" ] ++ after ++ requires;
    wants = [ "network-online.target" ];
    requires = [ "docker.service" ] ++ requires;
    wantedBy = [ "multi-user.target" ];
    serviceConfig = {
      ExecStartPre = "-${pkgs.docker}/bin/docker rm -f ${name}";
      ExecStart = "${pkgs.docker}/bin/docker run --rm --name ${name} --network host ${builtins.concatStringsSep " " args}";
      ExecStop = "${pkgs.docker}/bin/docker stop -t ${toString stopTimeout} ${name}";
      Restart = "always";
      RestartSec = 5;
      TimeoutStartSec = "15min"; # the first start pulls the image
    };
  };
  caddyVariables = {
    NL_HOST = host;
    NL_SITE = "${site}";
  };
in
{
  imports = [
    (modulesPath + "/profiles/qemu-guest.nix")
    # The server's own disk, which holds everything, the cache included: the build server has no volume.
    (common.disk "scsi-0QEMU_QEMU_HARDDISK_133178107")
  ];

  networking.hostName = "build";
  system.stateVersion = "26.05";

  boot.loader.grub = {
    enable = true;
    efiSupport = true;
    efiInstallAsRemovable = true;
  };
  boot.initrd.availableKernelModules = [ "ata_piix" "uhci_hcd" "virtio_pci" "virtio_scsi" "sd_mod" "sr_mod" ];

  # Hetzner gives the IPv4 address by DHCP and the IPv6 one only in its console. The second interface is Hetzner's
  # private network, also by DHCP.
  networking.useDHCP = false;
  networking.useNetworkd = true;
  systemd.network.networks."10-wan" = {
    matchConfig.MACAddress = "92:00:0a:7c:a9:7d";
    networkConfig.DHCP = "ipv4";
    address = [ "2a01:4f9:c015:fbaf::1/64" ];
    routes = [ { Gateway = "fe80::1"; } ];
  };
  systemd.network.networks."20-private" = {
    matchConfig.MACAddress = "86:00:00:11:87:d0";
    networkConfig.DHCP = "ipv4";
  };

  # The worker does not schedule by memory, so a large link (be-host's fat LTO link took about 10 GB before it was
  # removed) beside 15 other actions can run out; swap slows that down rather than OOM-killing the link. Swappiness 10
  # keeps the cache's files in the page cache rather than swapping out what runs.
  swapDevices = [ { device = "/swapfile"; size = 16384; } ];
  boot.kernel.sysctl."vm.swappiness" = 10;

  networking.firewall = {
    allowedTCPPorts = [ 80 443 ];
    allowedUDPPorts = [ 443 ];
  };

  virtualisation.docker.enable = true;
  # The pinned programs (above), and what the build helper's checkout runs.
  programs.nix-ld.enable = true;

  # Caddy's tokens, each made once and kept on the disk: NL_TUNNEL_TOKEN is clients' BE3_NL_TOKEN, NL_DASH_TOKEN the
  # dashboard's cookie (projects/monorepo/guides/build_server.md), NL_BUILDS_TOKEN what be-launcher asks the build helper
  # with. The build helper builds as any client does, with the first, in a file of its own. Read one with
  # `ssh root@nl.be3.pfg.pw cat /var/lib/nl-secrets/caddy.env`.
  systemd.services.nl-secrets = {
    description = "Caddy's tokens for the build server";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = ''
      install -d -m 0700 ${secrets}
      token() { head -c 32 /dev/urandom | ${pkgs.coreutils}/bin/base64 | tr -dc 'A-Za-z0-9'; }
      (umask 077; touch ${secrets}/caddy.env
        grep -q '^NL_TUNNEL_TOKEN=.' ${secrets}/caddy.env || echo "NL_TUNNEL_TOKEN=$(token)" >> ${secrets}/caddy.env
        grep -q '^NL_DASH_TOKEN=.' ${secrets}/caddy.env || echo "NL_DASH_TOKEN=$(token)" >> ${secrets}/caddy.env
        grep -q '^NL_BUILDS_TOKEN=.' ${secrets}/caddy.env || echo "NL_BUILDS_TOKEN=$(token)" >> ${secrets}/caddy.env
        sed -n 's/^NL_TUNNEL_TOKEN=/BE3_NL_TOKEN=/p' ${secrets}/caddy.env > ${secrets}/build-token.env)
    '';
  };

  systemd.tmpfiles.rules = [
    "d ${bbData}/worker/build 0755 root root -"
    "d ${bbData}/worker/cache 0755 root root -"
    "d ${bbData}/runner 0755 root root -"
    "d /var/lib/nl-stats 0755 root root -"
    # The containers' own users own their data.
    "d /var/lib/nl-prometheus 0755 65534 65534 -"
    "d /var/lib/nl-grafana 0755 472 0 -"
  ];

  # re-storage (projects/monorepo/crates/be-tool-re-storage), the cache and the front end, which passes executions on to bb-scheduler.
  systemd.services.re-storage = {
    description = "re-storage: the build server's cache, and the front end that passes executions to bb-scheduler";
    after = [ "network-online.target" ];
    wants = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];
    environment.NIX_LD_LIBRARY_PATH = nixLd;
    serviceConfig = {
      ExecStart = builtins.concatStringsSep " " [
        "${re-storage}/bin/re-storage"
        "--dir /var/lib/re-storage"
        "--listen ${buildbarn.storage}"
        "--scheduler http://${buildbarn.schedulerForClients}"
        "--metrics ${storageMetrics}"
        # Of the CPX62's 600 GB filesystem, on disk (blobs of 64 KiB and more are compressed): this, the worker's 60 GB
        # cache (buildbarn.nix), actions' directories (often over 10 GB for a verify), the swap file (17 GB),
        # the build helper (up to 12 GB, below), Prometheus (up to 20 GB) and the system with its images (about 10 GB). At 490 GB the disk was 97% full, with
        # 19 GB left for a Nix build or a growing journal; 450 leaves about 45.
        "--max-gb 450"
      ];
      StateDirectory = "re-storage";
      LimitNOFILE = 1048576;
      Restart = "always";
      RestartSec = 3;
      # It writes the last of its index when it stops.
      TimeoutStopSec = 60;
    } // common.answers pkgs "http://${storageMetrics}/metrics";
  };

  systemd.services.bb-scheduler = container {
    description = "Buildbarn's scheduler, which queues actions and shares the worker out between builds";
    name = "bb-scheduler";
    args = [
      "-v ${buildbarn.scheduler}:/config/scheduler.json:ro"
      bbSchedulerImage
      "/config/scheduler.json"
    ];
  };

  # bb_runner is a static binary, copied out of its installer's image for the runner's container to run.
  systemd.services.bb-runner-install = {
    description = "Copies bb_runner where the runner's container finds it";
    after = [ "docker.service" ];
    requires = [ "docker.service" ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      TimeoutStartSec = "15min";
      ExecStart = "${pkgs.docker}/bin/docker run --rm -v ${bbData}/runner:/bb ${bbRunnerInstallerImage}";
    };
  };

  systemd.services.bb-runner = container {
    description = "Buildbarn's runner, which runs each action in the action image";
    name = "bb-runner";
    requires = [ "bb-runner-install.service" ];
    stopTimeout = 30;
    args = [
      "--ulimit nofile=1048576:1048576"
      "-v ${buildbarn.runner}:/config/runner.json:ro"
      "-v ${bbData}/runner:/bb:ro"
      "-v ${bbData}/worker:/worker"
      actionImage
      "/bb/bb_runner /config/runner.json"
    ];
  };

  systemd.services.bb-worker = container {
    description = "Buildbarn's worker, which takes actions from the scheduler, fetches their inputs and stores their outputs";
    name = "bb-worker";
    after = [ "re-storage.service" "bb-scheduler.service" "bb-runner.service" ];
    stopTimeout = 30;
    args = [
      "--ulimit nofile=1048576:1048576"
      "-v ${buildbarn.worker}:/config/worker.json:ro"
      "-v ${bbData}/worker:/worker"
      bbWorkerImage
      "/config/worker.json"
    ];
  };

  # The server end of the relay's tunnel (projects/monorepo/guides/build_server.md, Behind a proxy).
  systemd.services.nl-tunnel = {
    description = "re-storage tunnel: carries a client's calls to re-storage inside a few long HTTP/1.1 requests";
    after = [ "network-online.target" "re-storage.service" ];
    wants = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];
    startLimitIntervalSec = 0;
    environment.NIX_LD_LIBRARY_PATH = nixLd;
    serviceConfig = {
      ExecStart = "${re-storage}/bin/re-storage tunnel --listen 127.0.0.1:50070 --upstream ${buildbarn.storage}";
      DynamicUser = true;
      # One for each session's connection to re-storage, and one for each request Caddy has under way or keeps a
      # connection for: 80 sessions of two long ones and a short.
      LimitNOFILE = 4096;
      # With all its 80 sessions' relays behind on their answers (MOST_SESSIONS and DOWN_BUFFER in
      # projects/monorepo/crates/be-tool-re-storage/src/tunnel.rs) it takes 2.7 GB, and their sockets up to 0.8 GB.
      MemoryMax = "4G";
      Restart = "always";
      RestartSec = 3;
    };
  };

  # The build helper (projects/be3/guides/build_helper.md) does its actions on the worker as every client does, so it needs
  # little here but disk: its checkout, buck-out and one signed APK, and it refuses to build when the disk is nearly full.
  # Between builds it waits for a request and nothing of buck2 runs. The Deploy workflow puts the two keys it cannot make there;
  # until then it does not start. A build runs a branch's own code as this user, who can read both.
  users.users.build-helper = {
    isSystemUser = true;
    group = "build-helper";
  };
  users.groups.build-helper = { };
  systemd.services.build-helper = {
    description = "Builds be-host's Android app at a commit on request, for be-launcher";
    after = [ "network-online.target" "nl-secrets.service" "re-storage.service" ];
    wants = [ "network-online.target" ];
    requires = [ "nl-secrets.service" ];
    wantedBy = [ "multi-user.target" ];
    unitConfig.ConditionPathExists = [ "${secrets}/build-helper.env" "${secrets}/ci-keystore.base64" ];
    path = [ pkgs.bash pkgs.curl pkgs.git ];
    environment = {
      BE3_BUILD_SERVER = host;
      HOME = builds;
      NIX_LD_LIBRARY_PATH = nixLd;
    };
    serviceConfig = {
      ExecStart = builtins.concatStringsSep " " [
        "${build-helper}/bin/build-helper"
        "--checkout ${builds}/checkout"
        "--state ${builds}/state"
        "--keystore %d/ci-keystore"
      ];
      # BUNNY_STORAGE_KEY, and BE3_NL_TOKEN.
      EnvironmentFile = [ "${secrets}/build-helper.env" "${secrets}/build-token.env" ];
      LoadCredential = "ci-keystore:${secrets}/ci-keystore.base64";
      User = "build-helper";
      StateDirectory = "build-helper";
      Restart = "always";
      RestartSec = 5;
      # The cache and the worker come first: a build waits for them, and when memory runs out it is what is killed.
      # That fails the build, and the service goes on.
      MemoryMax = "8G";
      OOMScoreAdjust = 900;
      OOMPolicy = "continue";
      CPUWeight = 10;
      IOWeight = 10;
      ProtectSystem = "strict";
      ProtectHome = true;
      PrivateTmp = true;
      NoNewPrivileges = true;
    };
  };

  services.caddy = {
    enable = true;
    configFile = common.caddyfile pkgs caddyVariables ./Caddyfile;
  };
  systemd.services.caddy = {
    after = [ "nl-secrets.service" "re-storage.service" ];
    requires = [ "nl-secrets.service" ];
    environment = caddyVariables;
    serviceConfig = common.caddyAdmin // { EnvironmentFile = "${secrets}/caddy.env"; };
  };

  # The dashboard (dashboard/, projects/monorepo/guides/build_server.md, The dashboard).
  services.prometheus.exporters.node = {
    enable = true;
    listenAddress = "127.0.0.1";
    port = 9100;
  };

  systemd.services.nl-stats = {
    description = "The build server's records of builds, for the dashboard (nl-stats.py)";
    after = [ "network-online.target" ];
    wants = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];
    # journalctl, to follow bb-worker's log for the CPU time of each build's actions.
    path = [ pkgs.systemd ];
    serviceConfig = {
      ExecStart = "${pkgs.python3}/bin/python3 ${./dashboard/nl-stats.py}";
      Restart = "always";
      RestartSec = 5;
      ProtectSystem = "strict";
      ReadWritePaths = [ "/var/lib/nl-stats" ];
      ProtectHome = true;
      PrivateTmp = true;
    };
  };

  systemd.services.nl-factory = {
    description = "The page that shows the agents' software factory at work (factory.py)";
    after = [ "network-online.target" ];
    wants = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];
    path = [ pkgs.git ];
    serviceConfig = {
      ExecStart = "${pkgs.python3}/bin/python3 ${./factory}/factory.py";
      DynamicUser = true;
      StateDirectory = "nl-factory"; # its clones, each of which it makes again when it is gone
      Restart = "always";
      RestartSec = 5;
      ProtectHome = true;
    };
  };

  systemd.services.nl-prometheus = container {
    description = "Prometheus, a year of the build server's metrics for the dashboard (prometheus.yml)";
    name = "nl-prometheus";
    args = [
      "--user 65534:65534"
      "-v ${./dashboard/prometheus.yml}:/etc/prometheus/prometheus.yml:ro"
      "-v /var/lib/nl-prometheus:/prometheus"
      prometheusImage
      "--config.file=/etc/prometheus/prometheus.yml --storage.tsdb.path=/prometheus"
      "--storage.tsdb.retention.time=400d --storage.tsdb.retention.size=20GB --web.listen-address=127.0.0.1:9090"
    ];
  };

  # Anyone past Caddy's gate is a viewer who can also explore: there is no login. The dashboards are build-server.json.
  systemd.services.nl-grafana = container {
    description = "Grafana, the build server's dashboard, behind Caddy's cookie gate (Caddyfile)";
    name = "nl-grafana";
    after = [ "nl-prometheus.service" "nl-stats.service" ];
    args = [
      "-e GF_SERVER_HTTP_ADDR=127.0.0.1 -e GF_SERVER_HTTP_PORT=3000 -e GF_SERVER_ROOT_URL=https://${host}/"
      "-e GF_AUTH_ANONYMOUS_ENABLED=true -e GF_AUTH_ANONYMOUS_ORG_ROLE=Viewer -e GF_AUTH_DISABLE_LOGIN_FORM=true"
      "-e GF_USERS_VIEWERS_CAN_EDIT=true -e GF_ANALYTICS_REPORTING_ENABLED=false -e GF_ANALYTICS_CHECK_FOR_UPDATES=false"
      "-e GF_ANALYTICS_CHECK_FOR_PLUGIN_UPDATES=false -e GF_NEWS_NEWS_FEED_ENABLED=false"
      "-e GF_DASHBOARDS_DEFAULT_HOME_DASHBOARD_PATH=/etc/grafana/dashboards/build-server.json"
      "-e GF_PATHS_PLUGINS=/etc/grafana/plugins"
      "-v /var/lib/nl-grafana:/var/lib/grafana"
      "-v ${grafanaProvisioning}:/etc/grafana/provisioning:ro"
      "-v ${grafanaDashboards}:/etc/grafana/dashboards:ro"
      "-v ${sqlitePlugin}:/etc/grafana/plugins:ro"
      "-v /var/lib/nl-stats:/var/lib/nl-stats:ro"
      grafanaImage
    ];
  };

  environment.systemPackages = [ pkgs.sqlite pkgs.htop pkgs.strace pkgs.perf ];
}
