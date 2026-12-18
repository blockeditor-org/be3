# Buildbarn's configurations on nl.be3.pfg.pw (default.nix runs each as a container): bb-scheduler, the queue;
# bb-worker, which fetches each action's inputs; and bb-runner, which runs the action inside the action image. Each is
# an attribute set written out as JSON, which Buildbarn reads as Jsonnet. The cache, and the front end that passes
# executions on to the scheduler, is re-storage (projects/monorepo/crates/be-tool-re-storage), which default.nix runs. Everything
# listens on 127.0.0.1, or on the socket between the worker and the runner; Caddy (Caddyfile) and the tunnel reach
# re-storage alone.
{ pkgs, actionImage }:
let
  # re-storage: default.nix gives it the same addresses.
  storage = "127.0.0.1:50052";
  schedulerForClients = "127.0.0.1:8982";
  schedulerForWorkers = "127.0.0.1:8983";

  # The one platform the worker offers: projects/monorepo/buck/tools/defs.bzl's worker_properties(), sorted by name as REv2 asks.
  platform.properties = [
    { name = "OSFamily"; value = "Linux"; }
    { name = "container-image"; value = "docker://${actionImage}"; }
  ];

  allow = { allow = { }; };
  # Of a call's own size: buck2 batches uploads and reads under what re-storage's Capabilities says, which is this.
  maximumMessageSizeBytes = 64 * 1024 * 1024;

  # Each component's metrics for Prometheus (dashboard/prometheus.yml), on a port of its own.
  global = port: {
    diagnosticsHttpServer = {
      httpServers = [ { listenAddresses = [ "127.0.0.1:${toString port}" ]; authenticationPolicy = allow; } ];
      enablePrometheus = true;
      enablePprof = true;
    };
  };

  grpcClient = address: { grpc.client.address = address; };

  json = name: value: pkgs.writeText "${name}.json" (builtins.toJSON value);
in
{
  inherit storage schedulerForClients;

  scheduler = json "bb-scheduler" {
    clientGrpcServers = [ { listenAddresses = [ schedulerForClients ]; authenticationPolicy = allow; } ];
    workerGrpcServers = [ { listenAddresses = [ schedulerForWorkers ]; authenticationPolicy = allow; } ];
    contentAddressableStorage = grpcClient storage;
    inherit maximumMessageSizeBytes;
    global = global 9981;
    executeAuthorizer = allow;
    modifyDrainsAuthorizer = allow;
    killOperationsAuthorizer = allow;
    synchronizeAuthorizer = allow;
    # Among queued actions, a free slot goes to the buck2 command (its tool_invocation_id) with the fewest actions
    # running, each command's share weighed by its priority: lower runs first, and CI sends 1000
    # (REMOTE_PRIORITY, projects/monorepo/buck/platforms/profile.bzl).
    actionRouter.simple = {
      # buck2 names the platform only in the Command, which the scheduler does not read, and leaves the Action's
      # empty; the worker's one platform is every action's.
      platformKeyExtractor.static = platform;
      invocationKeyExtractors = [ { toolInvocationId = { }; } ];
      initialSizeClassAnalyzer = {
        defaultExecutionTimeout = "3600s";
        maximumExecutionTimeout = "7200s";
      };
    };
    # The queue exists before the worker first asks for work, so a build started while it restarts waits for it.
    predeclaredPlatformQueues = [ { instanceNamePrefix = ""; inherit platform; sizeClasses = [ 0 ]; } ];
    platformQueueWithNoWorkersTimeout = "900s";
  };

  # The worker builds each action's input root under /worker/build by hardlinking files from its own cache under
  # /worker/cache, which it fills from re-storage, and uploads the outputs. /worker is the same directory in the
  # runner's container, so the runner sees each input root at the path the worker gives it.
  worker = json "bb-worker" {
    blobstore = {
      contentAddressableStorage = grpcClient storage;
      actionCache = grpcClient storage;
    };
    scheduler.address = schedulerForWorkers;
    inherit maximumMessageSizeBytes;
    global = global 9982;
    buildDirectories = [
      {
        native = {
          buildDirectoryPath = "/worker/build";
          cacheDirectoryPath = "/worker/cache";
          maximumCacheFileCount = 1000000;
          maximumCacheSizeBytes = 60 * 1000 * 1000 * 1000;
          cacheReplacementPolicy = "LEAST_RECENTLY_USED";
        };
        runners = [
          {
            endpoint.address = "unix:///worker/runner";
            # One per vCPU: at two per vCPU the big compiles every other action waits for ran on half a CPU.
            concurrency = 16;
            instanceNamePrefix = "";
            inherit platform;
            # Actions start with only the environment their command gives; the toolchain scripts use `env bash`.
            environmentVariables.PATH = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
            workerId.hostname = "nl.be3.pfg.pw";
          }
        ];
      }
    ];
    inputDownloadConcurrency = 64;
    outputUploadConcurrency = 64;
    directoryCache = {
      maximumCount = 100000;
      maximumSizeBytes = 256 * 1024 * 1024;
      cacheReplacementPolicy = "LEAST_RECENTLY_USED";
    };
  };

  runner = json "bb-runner" {
    buildDirectoryPath = "/worker/build";
    grpcServers = [ { listenPaths = [ "/worker/runner" ]; authenticationPolicy = allow; } ];
    global = global 9983;
    # Each action's TMPDIR is a directory of its own, removed with it.
    setTmpdirEnvironmentVariable = true;
  };
}
