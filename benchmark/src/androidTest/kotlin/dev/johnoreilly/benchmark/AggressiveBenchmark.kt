package dev.johnoreilly.benchmark

import androidx.benchmark.junit4.BenchmarkRule
import androidx.benchmark.junit4.measureRepeated
import kotlinx.coroutines.runBlocking
import org.junit.AfterClass
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.Parameterized
import java.util.concurrent.Callable
import java.util.concurrent.Executors

private fun Double.roundKotlin(decimals: Int): Double {
    var multiplier = 1.0
    repeat(decimals) { multiplier *= 10 }
    return kotlin.math.round(this * multiplier) / multiplier
}

private const val CALLS = 1_000

/** A chatty design: 1,000 small calls in one go, as a list could make per frame. */
class ChattyFrameBenchmark {
    @get:Rule val benchmark = BenchmarkRule()

    @Test fun kotlin1000Calls() = benchmark.measureRepeated {
        var v = 53.2743394
        repeat(CALLS) { v = (v + 0.0000001).roundKotlin(4) + 0.00001 }
        check(v > 0)
    }

    @Test fun rust1000Calls() = benchmark.measureRepeated {
        var v = 53.2743394
        repeat(CALLS) { v = uniffi.peopleinspace.round(v + 0.0000001, 4u) + 0.00001 }
        check(v > 0)
    }
}

/** 8 threads, each making 1,000 small calls at the same time. One measured op = all 8 done. */
class ParallelBenchmark {
    @get:Rule val benchmark = BenchmarkRule()

    private fun runOnAll(work: () -> Double) {
        val futures = pool.invokeAll(List(THREADS) { Callable { work() } })
        futures.forEach { check(it.get() > 0) }
    }

    @Test fun kotlin8Threads() = benchmark.measureRepeated {
        runOnAll {
            var v = 53.2743394
            repeat(CALLS) { v = (v + 0.0000001).roundKotlin(4) + 0.00001 }
            v
        }
    }

    @Test fun rust8Threads() = benchmark.measureRepeated {
        runOnAll {
            var v = 53.2743394
            repeat(CALLS) { v = uniffi.peopleinspace.round(v + 0.0000001, 4u) + 0.00001 }
            v
        }
    }

    companion object {
        const val THREADS = 8
        val pool = Executors.newFixedThreadPool(THREADS)

        @JvmStatic @AfterClass fun close() = pool.shutdown()
    }
}

/**
 * A full `refresh()`: a suspend call into Rust, Rust calling the Kotlin transport back, JSON
 * decoding, the SQLite write and the state update. No network: the transport returns at once.
 */
@RunWith(Parameterized::class)
class RefreshBenchmark(private val count: Int) {
    @get:Rule val benchmark = BenchmarkRule()

    private val repository = PeopleBenchmark.repositoryWith(count)

    @Test fun rustRefresh() = benchmark.measureRepeated {
        runBlocking { repository.refresh() }
        check(repository.people().size == count)
    }

    companion object {
        @JvmStatic @Parameterized.Parameters(name = "people={0}")
        fun counts() = listOf(10, 1000)
    }
}
