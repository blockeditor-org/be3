load("@root//projects/monorepo/buck/platforms:cross.bzl", "cross_setting")

# What projects/monorepo/buck/rust/third_party.bzl is told about a third-party crate that it
# cannot work out from cargo's plans alone, by crate name, or by name and
# version (jni-0.22.4) for that version alone. Features and
# dependencies are cargo's, per platform, so nothing here is about those unless
# it is a feature cargo would not have turned on. A crate's build script runs,
# as it does under cargo, unless build_script is False, and the libraries it
# links and the archives it compiles reach the link.
#
# Keys:
#   build_script        False to not run the crate's build script.
#   build_script_env    Environment for the build script, with buck2's macros.
#   rustc_flags         More flags for the library's compile.
#   plan_rustc_flags    plan: more flags for the library's compile there.
#   features            platform: features to turn on as well.
#   overlay             path in the crate: a file in this package that
#                       replaces it.
#   deps                More dependencies for the library.

# A -sys crate whose build script asks pkg-config, directly or through
# system-deps, how to link the library it binds: answered from the sysroot the
# target is built against (third-party/sysroot), and the libraries it names reach the
# link.
_PKG_CONFIG = {
    "build_script_env": {"PKG_CONFIG": "$(exe_target //third-party/sysroot:pkg-config)"},
}

# cc-rs adds a --target without an API level unless it sees one in the flags,
# and the NDK's headers then declare nothing newer than the oldest Android.
_ANDROID_API = {
    "CFLAGS_aarch64_linux_android": "--target=aarch64-linux-android28",
    "CXXFLAGS_aarch64_linux_android": "--target=aarch64-linux-android28",
}

FIXUPS = {
    # The text-changed event, ported from Flutter, counts back from len() - 1
    # as a signed index and relies on an empty string's wrapping to -1. With
    # overflow checks, as in a debug build, that subtraction panics on a Java
    # thread and aborts the app, so the crate wraps as it does in a release
    # build.
    "accesskit_android": {"rustc_flags": ["-Coverflow-checks=off"]},
    "alsa-sys": _PKG_CONFIG,
    # The build script runs bindgen over the SDK's CoreAudio headers. It asks
    # xcrun where the SDK is unless it is told, and bindgen loads libclang from
    # the path it is given; both come from projects/monorepo/buck/tools. libclang does not find
    # clang's own headers from where projects/monorepo/buck/tools puts it, so it is told where
    # they are.
    "coreaudio-sys": {
        "build_script_env": {
            "BINDGEN_EXTRA_CLANG_ARGS": "-resource-dir=$(location //projects/monorepo/buck/tools:llvm)/lib/clang/20",
            "COREAUDIO_SDK_PATH": "$(location //projects/monorepo/buck/tools:macos-sdk)",
            "LIBCLANG_PATH": "$(location //projects/monorepo/buck/tools:llvm)/lib",
        },
    },
    # jni-sys 0.4 takes a JNI function's boolean for a register that holds
    # nothing else, which arm64's C ABI does not promise: under Android's arm64
    # translation every call read as having thrown. The overlay reads the byte
    # alone. Drop it once jni-sys's jboolean is a u8 again.
    "jni-0.22.4": {"overlay": {"src/macros.rs": "overlays/jni/macros.rs"}},
    # wasm-bindgen 0.2.123 and later compile every binding away on WASI targets
    # (wasm-bindgen#5175), and the browser build is wasm32-wasip1-threads run
    # through wasm-bindgen, so its exports and imports vanished. These overlays
    # gate them on `target_family = "wasm"` alone, as 0.2.122 did. Refresh them
    # with each wasm-bindgen and js-sys, until wasm-bindgen can be asked to
    # bind a WASI module.
    "js-sys": {
        "overlay": {
            "src/futures/mod.rs": "overlays/js-sys/src/futures/mod.rs",
        },
    },
    # The build script lists the WebGL extensions for the library to include,
    # by absolute path into the directory it ran in. That directory is the
    # build script's own action's and is gone by the time the library
    # compiles, so the overlay's build script copies each one into OUT_DIR,
    # which the library's compile has, and includes it from there.
    "khronos_api": {"overlay": {"build.rs": "overlays/khronos_api/build.rs"}},
    "libseat-sys": _PKG_CONFIG,
    # The build script asks pkg-config for libudev, and then whether it has
    # udev_hwdb_new by compiling a program with a rustc it looks for on PATH,
    # which a worker does not have. So its answers are given here instead: the
    # sysroot's libudev, Ubuntu 24.04's, has the hwdb, and the crate links it.
    "libudev-sys": {
        "build_script": False,
        "rustc_flags": ["--cfg=hwdb", "-ludev"],
    },
    # The build script compiles one Objective-C file, which is what catches an
    # Objective-C exception on the way to Rust; cc-rs asks xcrun for the SDK
    # unless SDKROOT says.
    "objc2-exception-helper": {
        "build_script_env": {"SDKROOT": "$(location //projects/monorepo/buck/tools:macos-sdk)"},
    },
    # The build script compiles Oboe against the NDK. PROFILE only names a
    # prebuilt it would otherwise fetch.
    "oboe-sys": {"build_script_env": _ANDROID_API | {"PROFILE": "debug"}},
    # The build script asks pkg-config for gbm and compiles a probe against its
    # headers, with warnings as errors, to learn which of gbm's newer functions
    # the compositor can call. The compiler it is given carries the link's
    # flags as well, which a compile alone warns are unused. X11Wm::new_selection
    # never flushes its X connection, so Xwayland heard of a Wayland or be-host
    # selection only with the next request that did, and an X11 program pasting
    # straight after a copy read the old selection: the overlay flushes. Drop it
    # once smithay does.
    "smithay": {
        "build_script_env": {
            "CFLAGS": "-Wno-unused-command-line-argument",
            "PKG_CONFIG": "$(exe_target //third-party/sysroot:pkg-config)",
        },
        "overlay": {"src/xwayland/xwm/mod.rs": "overlays/smithay/xwm.rs"},
    },
    # V8, prebuilt and pinned per platform in third-party/v8, where cargo's
    # build script downloads it or builds it from source.
    "v8": {
        "build_script_env": {
            "RUSTY_V8_ARCHIVE": "$(location //third-party/v8:library)",
            "RUSTY_V8_SRC_BINDING": select({
                "DEFAULT": "",
                cross_setting("android_arm64"): "$(location //third-party/v8:android_arm64_binding)",
            }),
        },
        "overlay": {
            "build.rs": "overlays/v8/build.rs",
            "src/binding.rs": "overlays/v8/src/binding.rs",
        },
    },
    # vello_gpu 0.4 panics when a staging buffer has no mapped range, as on a
    # device lost in the middle of a frame (before wgpu reports it at the next
    # poll): the overlays skip the write instead, so the frame draws nothing.
    # It also makes a renderer's pipelines anew for each renderer, which compiles
    # its shaders again: mod.rs lets one share another's (`Renderer::another`).
    # And it makes all nine before the first frame, which draws with two: those that
    # take long are made as they are first drawn with (`LazyPipeline` in strip.rs),
    # which in blend.rs and filter.rs mostly indents what was there.
    # And each upload maps a range of its own, two calls of its host for an app, and
    # each frame makes the bind groups of the textures it samples: resources.rs
    # writes a scene's uploads at once, and strip.rs keeps the bind groups.
    # Drop each once vello_gpu has it.
    "vello_gpu": {
        "overlay": {
            "src/render/wgpu/mod.rs": "overlays/vello_gpu/render/wgpu/mod.rs",
            "src/render/wgpu/passes/blend.rs": "overlays/vello_gpu/render/wgpu/passes/blend.rs",
            "src/render/wgpu/passes/filter.rs": "overlays/vello_gpu/render/wgpu/passes/filter.rs",
            "src/render/wgpu/passes/strip.rs": "overlays/vello_gpu/render/wgpu/passes/strip.rs",
            "src/render/wgpu/resources.rs": "overlays/vello_gpu/render/wgpu/resources.rs",
        }
    },
    # Bindings on WASI targets, as for js-sys.
    "wasm-bindgen": {
        "overlay": {
            "src/externref.rs": "overlays/wasm-bindgen/src/externref.rs",
            "src/lib.rs": "overlays/wasm-bindgen/src/lib.rs",
            "src/rt/marker.rs": "overlays/wasm-bindgen/src/rt/marker.rs",
            "src/rt/mod.rs": "overlays/wasm-bindgen/src/rt/mod.rs",
        },
    },
    "wasm-bindgen-macro-support": {
        "overlay": {
            "src/codegen.rs": "overlays/wasm-bindgen-macro-support/src/codegen.rs",
        },
    },
    # What the app GPU API needs of wgpu 30. wgpu-core's backend panics on a
    # bundle that fails validation, where the host must report an app's
    # mistake as WebGPU does: the overlay sends it to the device's error sink.
    # And wgpu's WebGPU backend leaves a render pass's occlusion query set out
    # of the pass it begins in a browser. And `create_buffer_init` panics on a
    # lost device, whose buffers have no mapped range: the overlay returns the
    # buffer unfilled. Drop each change once wgpu has it.
    "wgpu": {
        "overlay": {
            "src/backend/webgpu.rs": "overlays/wgpu/webgpu.rs",
            "src/backend/wgpu_core.rs": "overlays/wgpu/wgpu_core.rs",
            "src/util/device.rs": "overlays/wgpu/util/device.rs",
        }
    },
    # wgpu-core refuses to configure a surface ("Failed to wait for GPU to come
    # idle"), which beui's handler panics on, when another thread submits between
    # its wait for the GPU and its look at whether anything is left. The overlay
    # configures then too, as what the surface was drawn with is done, and keeps
    # other threads' submits out of the configure itself. Drop it once wgpu has it.
    "wgpu-core": {
        "overlay": {
            "src/device/resource.rs": "overlays/wgpu-core/device/resource.rs",
        }
    },
    # Windows API imports as raw-dylib, which rustc turns into import stubs
    # itself, rather than through the import library windows_<arch>_msvc
    # vendors. That library is needed by every final link, and a build
    # script's link search path reaches only the compile of its own crate.
    # Under that cfg 0.53 re-exports windows-link's macro, a dependency cargo
    # adds only when it sees the cfg itself; the older versions ignore it.
    "windows-targets": {
        "deps": [":windows-link-0.2.1"],
        "rustc_flags": ["--cfg=windows_raw_dylib"],
    },
}
