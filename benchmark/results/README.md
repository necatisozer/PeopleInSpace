# Benchmark results

Raw output of the `:benchmark` module (Jetpack Microbenchmark JSON) and of the async traces, from a Pixel 8 (Android 17) unless the name says otherwise. They back the numbers in `ffi/patch_kotlin_bindings.py` and in mozilla/uniffi-rs#3115.

Before each run the device was idle: no instrumentation, UI automation or Maestro process, and thermal status 0. Microbenchmark cannot lock the CPU clocks on a non-rooted phone (`cpuLocked: false`), so expect run-to-run noise. A control row that doesn't touch UniFFI, `a_runBlockingWithThreadHop`, varied by up to ~2.5x between runs. Treat differences under ~30% in the async rows as noise unless they hold up across alternating runs.

## Most reliable: alternating runs (A/B/A/B/A/B)

Two builds that differ only in one change, run alternately three times each.

- `unconfined-aba/`: async callbacks on `Dispatchers.Default` (`default`) or `Dispatchers.Unconfined` (`unconfined`). Both builds have the call-status fix and attached callback threads.
- `attach-aba/`: callback threads not kept attached (`detached`) or kept attached with a `CallbackThreadInitializer` (`attached`). Both builds have the call-status fix and `Unconfined`. The `a0_callbackThreadBefore` log line confirmed the setting: `Thread-5` without it, `uniffi-callback` with it.

## Earlier runs, in the order they were made

Each comes from one run, so its comparisons are weaker than the alternating ones.

- `pixel8.json`, `emulator-pixel9fold.json`: first runs, unpatched bindings.
- `pixel8-aggressive.json`: chatty, parallel and large-list calls, unpatched bindings.
- `pixel8-breakdown.json`: where the cost of one call goes (JNA `Structure` versus a raw pointer), unpatched bindings.
- `pixel8-before.json`, `pixel8-after.json`: the same suite before and after the call-status patch.
- `pixel8-async.json`: first async breakdown, with the call-status patch.
- `pixel8-async-detached1.json`, `pixel8-async-attached.json`, `pixel8-async-detached2.json`: an earlier attached-threads comparison across builds. Its `f`-`h` rows installed the initializer at runtime, after JNA had registered the callbacks, so they don't measure attached threads.
- `pixel8-async-patched.json`: call-status patch and attached threads.
- `pixel8-async-unconfined.json`: all three patches.

## Async traces

`async-trace/` holds timestamped traces of one `refresh()` across the Kotlin/Swift-Rust boundary: in the test process and the foreground app on the Pixel 8 (with CPU frequency samples), in the app with the cores kept busy, and in the app on an iPhone 13 Pro. `tools/` has the temporary instrumentation and analysis scripts that produced them. They are not part of the build.
