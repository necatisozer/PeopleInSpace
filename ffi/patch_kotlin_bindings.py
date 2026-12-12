"""Patches the Kotlin bindings UniFFI 0.32 generates, so a call into Rust allocates nothing.

The generated code creates a JNA `Structure` (UniffiRustCallStatus, with a nested RustBuffer)
for every call and passes it by reference, so JNA also writes and reads it around the call.
Measured on a Pixel 8, that is ~12 µs and ~45 allocations of a ~13 µs call; the call itself,
with the status as a plain pointer, is ~0.14 µs (benchmark/BreakdownBenchmark.kt).

This rewrites Kotlin-to-Rust calls to pass a reused native buffer instead: one per thread and
nesting depth, so a Rust call made from inside a callback does not overwrite the outer call's
status. A Structure is built only when a call fails, to reuse the generated error handling.

It also keeps the native threads that call back into Kotlin (tokio's workers and blocking pool)
attached to the JVM. By default JNA attaches such a thread for each callback and detaches it on
return, creating a new java.lang.Thread every time. In alternating runs on a Pixel 8, a 10-person
refresh() went from ~2.7 to ~1.6 ms with them kept attached; a plain async call gained nothing,
since with Unconfined its callback already runs on an attached Java thread
(benchmark/results/attach-aba). The initializer is set in UniffiLib's init because JNA reads it
when it first sees a callback. The threads are daemons, and JNA detaches a native thread when it
exits.

Last, a Kotlin implementation of an async callback interface (the HttpTransport) starts on the
thread Rust called it from (Dispatchers.Unconfined), not on Dispatchers.Default. The hop cost a
thread wakeup each way, and on a Pixel 8 the Default worker ran on a little core at low clock.
In alternating runs, a one-person async call went from ~810 to ~95 µs and a 10-person refresh()
from 2.4-4.0 to ~1.6 ms (benchmark/results/unconfined-aba). The callback's code runs on Rust's
thread until it first suspends; a transport that suspends on I/O at once, as OkHttp and Ktor do,
gives that thread back right away.

Each edit must match what UniFFI generated; if one does not (a new UniFFI version), this fails
the build instead of shipping half-patched bindings.

Usage: python3 ffi/patch_kotlin_bindings.py <path to peopleinspace.kt>
"""

import re
import sys

OLD_CALL = """private inline fun <U, E: kotlin.Exception> uniffiRustCallWithError(errorHandler: UniffiRustCallStatusErrorHandler<E>, callback: (UniffiRustCallStatus) -> U): U {
    var status = UniffiRustCallStatus()
    val return_value = callback(status)
    uniffiCheckCallStatus(errorHandler, status)
    return return_value
}"""

NEW_CALL = """// Patched by ffi/patch_kotlin_bindings.py: the call status is a reused native buffer, one per
// thread and nesting depth, instead of a new JNA Structure per call.
private val UNIFFI_CALL_STATUS_SIZE: Long = UniffiRustCallStatus().size().toLong()

private class UniffiCallStatusStack {
    private val slots = ArrayList<com.sun.jna.Memory>()
    private var depth = 0

    fun push(): com.sun.jna.Memory {
        if (depth == slots.size) slots.add(com.sun.jna.Memory(UNIFFI_CALL_STATUS_SIZE))
        val status = slots[depth++]
        status.clear()
        return status
    }

    fun pop() {
        depth--
    }
}

private val uniffiCallStatusStacks = object : ThreadLocal<UniffiCallStatusStack>() {
    override fun initialValue() = UniffiCallStatusStack()
}

private inline fun <U, E: kotlin.Exception> uniffiRustCallWithError(errorHandler: UniffiRustCallStatusErrorHandler<E>, callback: (Pointer) -> U): U {
    val stack = uniffiCallStatusStacks.get()!!
    val status = stack.push()
    try {
        val return_value = callback(status)
        if (status.getByte(0) != UNIFFI_CALL_SUCCESS) {
            val failed = Structure.newInstance(UniffiRustCallStatus::class.java, status)
            failed.read()
            uniffiCheckCallStatus(errorHandler, failed)
        }
        return return_value
    } finally {
        stack.pop()
    }
}"""

EDITS = [
    # (old, new, expected count)
    (OLD_CALL, NEW_CALL, 1),
    (
        "private inline fun <U> uniffiRustCall(callback: (UniffiRustCallStatus) -> U): U {",
        "private inline fun <U> uniffiRustCall(callback: (Pointer) -> U): U {",
        1,
    ),
    (
        "    completeFunc: (Long, UniffiRustCallStatus) -> F,",
        "    completeFunc: (Long, Pointer) -> F,",
        1,
    ),
    # Async callbacks (uniffiTraitInterfaceCallAsync and its WithError twin) run on the thread
    # Rust called from, instead of hopping to Dispatchers.Default.
    (
        "    val job = GlobalScope.launch coroutineBlock@ {",
        "    val job = GlobalScope.launch(kotlinx.coroutines.Dispatchers.Unconfined) coroutineBlock@ {",
        2,
    ),
]

# Every `external fun` that takes the status by reference.
EXTERNAL_STATUS = re.compile(r"(external fun [^\n]*?uniffi_out_err: )UniffiRustCallStatus,")

LIB_INIT = """    init {
        Native.register(UniffiLib::class.java, findLibraryName(componentName = "peopleinspace"))"""


def callback_objects(text: str) -> list[str]:
    """The Kotlin objects Rust calls back into: the future continuation and every method,
    free and clone of each callback interface."""
    objects = ["uniffiRustFutureContinuationCallbackImpl"]
    outer = None
    for line in text.splitlines():
        top = re.match(r"internal object (uniffiCallbackInterface\w+) \{", line)
        if top:
            outer = top.group(1)
            continue
        nested = re.match(r"    internal object (`?\w+`?): UniffiCallbackInterface", line)
        if outer and nested:
            objects.append(f"{outer}.{nested.group(1)}")
        elif line.startswith("}"):
            outer = None
    return objects


def keep_callback_threads_attached(text: str) -> tuple[str, int]:
    if text.count(LIB_INIT) != 1 or "internal object uniffiRustFutureContinuationCallbackImpl" not in text:
        sys.exit("patch_kotlin_bindings: UniffiLib init or the continuation callback changed")
    objects = callback_objects(text)
    listed = ",\n".join(f"            {o}" for o in objects)
    attach = f"""    init {{
        // Patched by ffi/patch_kotlin_bindings.py: keep native threads that call back into
        // Kotlin attached, instead of a new java.lang.Thread per callback. Set before the
        // callbacks are first handed to Rust, when JNA reads it.
        val uniffiKeepAttached = com.sun.jna.CallbackThreadInitializer(true, false, "uniffi-callback")
        listOf<com.sun.jna.Callback>(
{listed},
        ).forEach {{ Native.setCallbackThreadInitializer(it, uniffiKeepAttached) }}
        Native.register(UniffiLib::class.java, findLibraryName(componentName = "peopleinspace"))"""
    return text.replace(LIB_INIT, attach), len(objects)


def main(path: str) -> None:
    with open(path, encoding="utf-8") as f:
        text = f.read()
    if "Patched by ffi/patch_kotlin_bindings.py" in text:
        sys.exit(f"{path} is already patched; regenerate it first")

    for old, new, expected in EDITS:
        found = text.count(old)
        if found != expected:
            sys.exit(f"patch_kotlin_bindings: expected {expected} of {old.splitlines()[0]!r}, found {found}")
        text = text.replace(old, new)

    text, externals = EXTERNAL_STATUS.subn(r"\1Pointer,", text)
    if externals == 0:
        sys.exit("patch_kotlin_bindings: no `external fun` takes uniffi_out_err; UniFFI changed")

    text, callbacks = keep_callback_threads_attached(text)

    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"patch_kotlin_bindings: patched {path} ({externals} Rust functions, {callbacks} callbacks)")


if __name__ == "__main__":
    main(sys.argv[1])
