package dev.johnoreilly.benchmark

import androidx.benchmark.junit4.BenchmarkRule
import androidx.benchmark.junit4.measureRepeated
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import org.junit.FixMethodOrder
import org.junit.Rule
import org.junit.Test
import org.junit.runners.MethodSorters
import uniffi.peopleinspace.HttpRequest
import uniffi.peopleinspace.HttpResponse
import uniffi.peopleinspace.HttpTransport
import uniffi.peopleinspace.PeopleInSpaceApi
import uniffi.peopleinspace.PersonListObserver
import uniffi.peopleinspace.PersonListUiState
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit

/**
 * Where an async call's time goes: each row adds one step to the one before. The bindings are
 * patched by ffi/patch_kotlin_bindings.py; a0 logs the thread Rust calls Kotlin back on, which is
 * "uniffi-callback" while the callback threads are kept attached.
 */
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class AsyncBreakdownBenchmark {
    @get:Rule val benchmark = BenchmarkRule()

    private class Transport(private val body: ByteArray) : HttpTransport {
        override suspend fun send(request: HttpRequest) = HttpResponse(status = 200u, body = body)
    }

    private fun astros(count: Int) = (1..count).joinToString(",", "{\"message\":\"success\",\"number\":$count,\"people\":[", "]}") {
        "{\"craft\":\"ISS\",\"name\":\"Person $it\"}"
    }.toByteArray()

    private val api1 = PeopleInSpaceApi(Transport(astros(1)))
    private val api10 = PeopleInSpaceApi(Transport(astros(10)))
    private val repository10 = PeopleBenchmark.repositoryWith(10)

    /** Name of the thread Rust calls Kotlin back on. */
    @Test fun a0_callbackThreadBefore() {
        android.util.Log.i("AsyncBreakdown", "callback thread before: ${callbackThreadName()}")
    }

    /** The coroutine bridge alone: runBlocking plus a hop to another thread and back. */
    @Test fun a_runBlockingWithThreadHop() = benchmark.measureRepeated {
        runBlocking { withContext(Dispatchers.Default) { 1 } }
    }

    /** A plain synchronous call, for scale. */
    @Test fun b_syncCall() = benchmark.measureRepeated {
        check(uniffi.peopleinspace.round(1.23456, 2u) > 0)
    }

    /** Async call into Rust, Rust calls the Kotlin transport back, 1 record decoded. */
    @Test fun c_fetchPeople1() = benchmark.measureRepeated { runBlocking { check(api1.fetchPeople().number == 1) } }

    /** The same with 10 records. */
    @Test fun d_fetchPeople10() = benchmark.measureRepeated { runBlocking { check(api10.fetchPeople().number == 10) } }

    /** The full refresh: adds the SQLite write and the state update. */
    @Test fun e_refresh10() = benchmark.measureRepeated { runBlocking { repository10.refresh() } }

    private fun callbackThreadName(): String {
        val names = ArrayBlockingQueue<String>(16)
        val subscription = repository10.observePersonList(object : PersonListObserver {
            override fun onState(state: PersonListUiState) { names.offer(Thread.currentThread().name) }
        })
        try {
            return names.poll(5, TimeUnit.SECONDS) ?: "no callback"
        } finally {
            subscription.cancel()
        }
    }
}
