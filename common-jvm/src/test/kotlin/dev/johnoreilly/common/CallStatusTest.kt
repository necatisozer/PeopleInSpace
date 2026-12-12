package dev.johnoreilly.common

import kotlinx.coroutines.runBlocking
import uniffi.peopleinspace.CoreException
import uniffi.peopleinspace.HttpRequest
import uniffi.peopleinspace.HttpResponse
import uniffi.peopleinspace.HttpTransport
import uniffi.peopleinspace.PeopleInSpaceApi
import uniffi.peopleinspace.PeopleInSpaceRepository
import uniffi.peopleinspace.round
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/**
 * The call status of every Kotlin-to-Rust call is a reused native buffer (ffi/patch_kotlin_bindings.py).
 * These cover what a shared buffer could break: errors, the calls after them, nesting and threads.
 */
class CallStatusTest {
    private val astros = """{"message":"success","number":2,"people":[
        {"craft":"ISS","name":"A"},{"craft":"ISS","name":"B"}]}""".toByteArray()

    private class Transport(val status: Int, val body: ByteArray, val inside: () -> Unit = {}) : HttpTransport {
        override suspend fun send(request: HttpRequest): HttpResponse {
            inside()
            return HttpResponse(status = status.toUShort(), body = body)
        }
    }

    private fun badRepository() = PeopleInSpaceRepository("/nonexistent-dir/a/b/people.db", Transport(200, astros))

    @Test fun syncErrorIsThrownAndTheNextCallSucceeds() {
        assertFailsWith<CoreException.Database> { badRepository() }
        assertEquals(53.2743, round(53.2743394, 4u))
    }

    @Test fun asyncErrorsKeepTheirType() = runBlocking {
        assertEquals(404.toUShort(), assertFailsWith<CoreException.Http> {
            PeopleInSpaceApi(Transport(404, ByteArray(0))).fetchPeople()
        }.status)
        assertFailsWith<CoreException.Decode> { PeopleInSpaceApi(Transport(200, "{".toByteArray())).fetchPeople() }
        assertEquals(2, PeopleInSpaceApi(Transport(200, astros)).fetchPeople().number)
    }

    @Test fun rustCallsFromInsideACallbackDoNotDisturbTheOuterCall() = runBlocking {
        val transport = Transport(200, astros) {
            assertEquals(-9.0514, round(-9.0514163, 4u))
            assertFailsWith<CoreException.Database> { badRepository() }
        }
        assertEquals(2, PeopleInSpaceApi(transport).fetchPeople().number)
    }

    @Test fun threadsDoNotShareAStatus() {
        val pool = Executors.newFixedThreadPool(8)
        try {
            val results = pool.invokeAll(List(8) { i ->
                Callable {
                    repeat(2_000) { n ->
                        if (n % 100 == 0) assertFailsWith<CoreException.Database> { badRepository() }
                        val v = i + n / 10_000.0
                        assertEquals(Math.rint(v * 100) / 100, round(v, 2u))
                    }
                }
            })
            results.forEach { it.get() }
        } finally {
            pool.shutdown()
        }
    }
}
