package dev.johnoreilly.benchmark

import androidx.benchmark.junit4.BenchmarkRule
import androidx.benchmark.junit4.measureRepeated
import kotlinx.coroutines.runBlocking
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.Parameterized
import uniffi.peopleinspace.Assignment
import uniffi.peopleinspace.HttpRequest
import uniffi.peopleinspace.HttpResponse
import uniffi.peopleinspace.HttpTransport
import uniffi.peopleinspace.PeopleInSpaceRepository

/** The KMP version's helper (`dev.johnoreilly.common.util.Formatting.kt`), unchanged. */
private fun Double.roundKotlin(decimals: Int): Double {
    var multiplier = 1.0
    repeat(decimals) { multiplier *= 10 }
    return kotlin.math.round(this * multiplier) / multiplier
}

/** One small call each way: a number in, a number out. Measures the per-call boundary cost. */
class RoundBenchmark {
    @get:Rule val benchmark = BenchmarkRule()

    private var value = 53.2743394

    @Test fun kotlin() = benchmark.measureRepeated {
        value = (value + 0.0000001).roundKotlin(4) + 0.00001
    }

    @Test fun rust() = benchmark.measureRepeated {
        value = uniffi.peopleinspace.round(value + 0.0000001, 4u) + 0.00001
    }
}

/**
 * The cached people list read through the real API (`repository.people()`), against handing
 * the same Kotlin list around (what the KMP repository did in memory). Each Rust call
 * serializes every record into a buffer and builds new Kotlin objects from it.
 */
@RunWith(Parameterized::class)
class PeopleBenchmark(private val count: Int) {
    @get:Rule val benchmark = BenchmarkRule()

    private val repository = repositoryWith(count)
    private val kotlinList: List<Assignment> = repository.people().also { assertEquals(count, it.size) }

    @Test fun kotlinCopy() = benchmark.measureRepeated {
        check(ArrayList(kotlinList).size == count)
    }

    @Test fun rust() = benchmark.measureRepeated {
        check(repository.people().size == count)
    }

    companion object {
        @JvmStatic @Parameterized.Parameters(name = "people={0}")
        fun counts() = listOf(10, 100, 1000, 10_000)

        private val repositories = mutableListOf<PeopleInSpaceRepository>()

        /** An in-memory repository synced from a fake transport that serves [count] people. */
        internal fun repositoryWith(count: Int): PeopleInSpaceRepository {
            val repository = PeopleInSpaceRepository(":memory:", FakeTransport(astrosJson(count)))
            runBlocking { repository.refresh() }
            repositories += repository
            return repository
        }

        @JvmStatic @AfterClass fun close() = repositories.forEach { it.close() }

        /** Records shaped like the real feed: a name, a craft, an image URL and a bio. */
        private fun astrosJson(count: Int): ByteArray {
            val bio = "Astronaut and engineer. ".repeat(10)
            val people = (1..count).joinToString(",") { i ->
                """{"craft":"ISS","name":"Person $i","personImageUrl":"https://example.com/p/$i.jpg",""" +
                    """"personBio":"$bio","nationality":"Earth"}"""
            }
            return """{"message":"success","number":$count,"people":[$people]}""".toByteArray()
        }
    }
}

private class FakeTransport(private val body: ByteArray) : HttpTransport {
    override suspend fun send(request: HttpRequest) = HttpResponse(status = 200u, body = body)
}
