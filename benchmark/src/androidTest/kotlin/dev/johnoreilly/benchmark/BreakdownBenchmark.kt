package dev.johnoreilly.benchmark

import androidx.benchmark.junit4.BenchmarkRule
import androidx.benchmark.junit4.measureRepeated
import com.sun.jna.Memory
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure
import org.junit.Rule
import org.junit.Test

/** Same layout as the generated `RustBuffer`. */
@Structure.FieldOrder("capacity", "len", "data")
open class RawRustBuffer : Structure() {
    @JvmField var capacity: Long = 0
    @JvmField var len: Long = 0
    @JvmField var data: Pointer? = null

    class ByValue : RawRustBuffer(), Structure.ByValue
}

/** Same layout as the generated `UniffiRustCallStatus`, which UniFFI allocates for every call. */
@Structure.FieldOrder("code", "error_buf")
open class RawCallStatus : Structure() {
    @JvmField var code: Byte = 0
    @JvmField var error_buf: RawRustBuffer.ByValue = RawRustBuffer.ByValue()
}

/** Direct-mapped JNA bindings to the same Rust symbols UniFFI calls, minus UniFFI's wrapper. */
object RawWithStruct {
    init { Native.register(RawWithStruct::class.java, "peopleinspace") }
    external fun uniffi_common_checksum_func_round(): Short
    external fun uniffi_common_fn_func_round(value: Double, decimals: Int, status: RawCallStatus): Double
}

/** The same function, with the call status passed as a plain pointer instead of a Structure. */
object RawWithPointer {
    init { Native.register(RawWithPointer::class.java, "peopleinspace") }
    external fun uniffi_common_fn_func_round(value: Double, decimals: Int, status: Pointer): Double
}

/**
 * Splits one UniFFI call into its parts. The difference between neighbouring rows is the cost
 * of one part: the bare JNA call, the call-status Structure, its allocation, the wrapper.
 */
class BreakdownBenchmark {
    @get:Rule val benchmark = BenchmarkRule()

    private var value = 53.2743394

    /** 1. A JNA direct call with no arguments and no status: the floor of JNA itself. */
    @Test fun a_jnaCallNoArgs() = benchmark.measureRepeated {
        check(RawWithStruct.uniffi_common_checksum_func_round().toInt() != 0)
    }

    /** 2. round() with the status as a reused native pointer: JNA call with arguments. */
    @Test fun b_jnaCallPointerStatus() {
        val status = Memory(64)
        benchmark.measureRepeated {
            status.setByte(0, 0)
            value = RawWithPointer.uniffi_common_fn_func_round(value + 0.0000001, 4, status) + 0.00001
            check(status.getByte(0).toInt() == 0)
        }
    }

    /** 3. round() with one reused Structure: adds JNA writing and reading the Structure. */
    @Test fun c_jnaCallReusedStruct() {
        val status = RawCallStatus()
        benchmark.measureRepeated {
            value = RawWithStruct.uniffi_common_fn_func_round(value + 0.0000001, 4, status) + 0.00001
            check(status.code.toInt() == 0)
        }
    }

    /** 4. round() with a new Structure each call: what UniFFI's generated code does. */
    @Test fun d_jnaCallNewStruct() = benchmark.measureRepeated {
        val status = RawCallStatus()
        value = RawWithStruct.uniffi_common_fn_func_round(value + 0.0000001, 4, status) + 0.00001
        check(status.code.toInt() == 0)
    }

    /** 5. Only allocating the Structure, no call. */
    @Test fun e_newStructOnly() = benchmark.measureRepeated {
        check(RawCallStatus().code.toInt() == 0)
    }

    /** 6. The generated UniFFI function, for reference. */
    @Test fun f_uniffiGenerated() = benchmark.measureRepeated {
        value = uniffi.peopleinspace.round(value + 0.0000001, 4u) + 0.00001
    }
}
