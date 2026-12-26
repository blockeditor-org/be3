# What a test linking be-host's library runs with: be-host's own tests, and those that run its
# root path in process (projects/be3/crates/be-sim-host).
#
# be-host links system libraries the worker's image does not have, such as
# ALSA, so its tests load them from the
# sysroot it was linked against. The app surface presenter's tests draw
# through lavapipe, as the renderer's do, and the Wayland compositor's build a
# keyboard from the test runtime's keymaps, as be-host-wayland's do. The tray's run a
# private D-Bus bus with the test runtime's daemon.
HOST_TEST_ENVIRONMENT = {
    "BE3_DBUS_DAEMON": "$(location //third-party/sysroot:amd64-test)/usr/bin/dbus-daemon",
    "LD_LIBRARY_PATH": "$(location //third-party/sysroot:amd64)/usr/lib/x86_64-linux-gnu:$(location //third-party/sysroot:amd64-test)/usr/lib/x86_64-linux-gnu",
    "VK_ICD_FILENAMES": "$(location //third-party/sysroot:lavapipe_icd.json)",
    "XKB_CONFIG_ROOT": "$(location //third-party/sysroot:amd64-test)/usr/share/X11/xkb",
}
