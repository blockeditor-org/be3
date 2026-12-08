# Buildbarn's configurations on nl.be3.pfg.pw (default.nix runs each as a container): bb-storage, which is the
# server's front end and its cache; bb-scheduler, its queue; bb-worker, which fetches each action's inputs; and
# bb-runner, which runs the action inside the action image. Each is an attribute set written out as JSON, which
# Buildbarn reads as Jsonnet. Everything listens on 127.0.0.1, or on the socket between the worker and the runner;
# Caddy (Caddyfile) and the tunnel reach bb-storage alone, which passes executions on to the scheduler.
{ pkgs, actionImage }:
let
  storage = "127.0.0.1:50052";
  schedulerForClients = "127.0.0.1:8982";
  schedulerForWorkers = "127.0.0.1:8983";

  # The one platform the worker offers: buck/tools/defs.bzl's worker_properties(), sorted by name as REv2 asks.
  platform.properties = [
    { name = "OSFamily"; value = "Linux"; }
    { name = "container-image"; value = "docker://${actionImage}"; }
  ];

  allow = { allow = { }; };
  # Of a call's own size: buck2 batches uploads and reads under what Capabilities says, which is this.
  maximumMessageSizeBytes = 64 * 1024 * 1024;

  # Each component's metrics for Prometheus (dashboard/prometheus.yml), on a port of its own.
  global = port: {
    diagnosticsHttpServer = {
      httpServers = [ { listenAddresses = [ "127.0.0.1:${toString port}" ]; authenticationPolicy = allow; } ];
      enablePrometheus = true;
      enablePprof = true;
    };
  };

  # A store on one file under /var/lib/buildbarn/storage that keeps its contents across a restart. Data is written
  # into the newest blocks; reading anything in the oldest copies it forward, and when the newest are full the oldest
  # block is dropped whole, so what is read stays and what is not goes, about in the order it was last used.
  local = { name, sizeBytes, keyLocationMapSizeBytes, newBlocks }: {
    local = {
      keyLocationMap = {
        onBlockDevice.file = {
          path = "/storage/${name}/key_location_map";
          sizeBytes = keyLocationMapSizeBytes;
        };
        maximumGetAttempts = 16;
        maximumPutAttempts = 64;
      };
      oldBlocks = 8;
      currentBlocks = 24;
      inherit newBlocks;
      blocksOnBlockDevice = {
        source.file = {
          path = "/storage/${name}/blocks";
          inherit sizeBytes;
        };
        spareBlocks = 3;
      };
      persistent = {
        stateDirectoryPath = "/storage/${name}/persistent_state";
        minimumEpochInterval = "300s";
      };
    };
  };

  grpcClient = address: { grpc.client.address = address; };

  json = name: value: pkgs.writeText "${name}.json" (builtins.toJSON value);
in
{
  storage = json "bb-storage" {
    grpcServers = [
      {
        listenAddresses = [ storage ];
        authenticationPolicy = allow;
        maximumReceivedMessageSizeBytes = maximumMessageSizeBytes;
        # re-relay's tunnel pings every 30 s of quiet (scripts/internal/re-relay/tunnel.go), which gRPC's default
        # of one ping in 5 minutes would answer by closing the connection.
        keepaliveEnforcementPolicy = {
          minTime = "10s";
          permitWithoutStream = true;
        };
        # Enough window for a fast transfer across an ocean, as the tunnel's own.
        initialWindowSizeBytes = 8 * 1024 * 1024;
        initialConnWindowSizeBytes = 16 * 1024 * 1024;
      }
    ];
    # Execute and WaitExecution go to the scheduler, with buck2's RequestMetadata, whose tool_invocation_id the
    # scheduler shares the worker out by.
    schedulers."" = {
      endpoint = {
        address = schedulerForClients;
        addMetadataJmespathExpression.expression = ''
          {"build.bazel.remote.execution.v2.requestmetadata-bin": incomingGRPCMetadata."build.bazel.remote.execution.v2.requestmetadata-bin"}
        '';
      };
    };
    executeAuthorizer = allow;
    inherit maximumMessageSizeBytes;
    global = global 9980;
    # Of the CPX62's 643 GB disk: this, the action cache, the worker's 60 GB cache (below), actions' directories (often
    # over 10 GB for a verify), the swap file (16 GB), Prometheus (up to 20 GB) and the system with its images. A
    # blob must fit in one block, a 38th of this: 11.8 GB. The key-location map's 16 million slots are several
    # times the about 2 million blobs this holds (926,000 filled 251 GB under NativeLink).
    contentAddressableStorage = {
      backend = local {
        name = "cas";
        sizeBytes = 450 * 1000 * 1000 * 1000;
        keyLocationMapSizeBytes = 1024 * 1024 * 1024;
        newBlocks = 3;
      };
      getAuthorizer = allow;
      putAuthorizer = allow;
      findMissingAuthorizer = allow;
    };
    # An action result whose outputs are no longer in the CAS answers NOT_FOUND, so buck2 runs the action again
    # rather than failing to download them. 488,000 results filled 2 GB under NativeLink.
    actionCache = {
      backend.completenessChecking = {
        backend = local {
          name = "ac";
          sizeBytes = 4 * 1000 * 1000 * 1000;
          keyLocationMapSizeBytes = 256 * 1024 * 1024;
          newBlocks = 1;
        };
        maximumTotalTreeSizeBytes = 64 * 1024 * 1024;
      };
      getAuthorizer = allow;
      putAuthorizer = allow;
    };
  };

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
    # (REMOTE_PRIORITY, buck/platforms/profile.bzl).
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
  # /worker/cache, which it fills from bb-storage, and uploads the outputs. /worker is the same directory in the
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
