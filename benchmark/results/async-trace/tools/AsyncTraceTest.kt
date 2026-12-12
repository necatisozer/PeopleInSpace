package dev.johnoreilly.benchmark

import android.util.Log
import kotlinx.coroutines.runBlocking
import org.junit.Test
import uniffi.peopleinspace.UniffiTrace

/**
 * Temporary: splits one `refresh()` (10 people) into the steps of the async bridge, using
 * timestamps that a traced copy of the bindings records. Not a microbenchmark: it logs the
 * median time of each step over many refreshes.
 */
class AsyncTraceTest {
    private val names = mapOf(
        0 to "call", 1 to "poll>", 2 to "poll<", 3 to "wake-cb", 4 to "resumed",
        5 to "complete", 15 to "lifted", 6 to "freed", 7 to "transport>", 8 to "transport<",
        9 to "launch-start", 10 to "send-done", 11 to "written", 16 to "resp-lowered", 17 to "status-new", 18 to "result-new", 19 to "req-lifted", 12 to "result-cb<", 13 to "return",
    )

    @Test fun traceRefresh() {
        val repository = PeopleBenchmark.repositoryWith(10)
        repeat(3000) { runBlocking { repository.refresh() } }

        val runs = 2000
        UniffiTrace.idx.set(0)
        UniffiTrace.on = true
        repeat(runs) {
            UniffiTrace.mark(0)
            runBlocking { repository.refresh() }
            UniffiTrace.mark(13)
        }
        UniffiTrace.on = false

        val n = UniffiTrace.idx.get()
        val threadNames = Thread.getAllStackTraces().keys.associate { it.id to it.name }
        // Cut the event stream into one list per refresh.
        val iterations = mutableListOf<List<Int>>()
        var current = mutableListOf<Int>()
        for (i in 0 until n) {
            current += i
            if (UniffiTrace.ev[i] == 13) { iterations += current; current = mutableListOf() }
        }
        val callerTid = UniffiTrace.tid[iterations[0][0]]
        // Group refreshes by their order of events, then report the common shapes.
        val bySignature = iterations.groupBy { it -> it.joinToString(" ") { e -> "${UniffiTrace.ev[e]}" } }
        Log.i(TAG, "refreshes=$runs shapes=${bySignature.size}")
        val totals = iterations.map { (UniffiTrace.t[it.last()] - UniffiTrace.t[it.first()]) / 1000.0 }.sorted()
        val cpuCounts = (0 until n).groupingBy { UniffiTrace.cpu[it] }.eachCount().toSortedMap()
        Log.i(TAG, "events per cpu: $cpuCounts")
        Log.i(TAG, "total median=%.1fus p10=%.1f p90=%.1f".format(totals[totals.size / 2], totals[totals.size / 10], totals[totals.size * 9 / 10]))
        for ((signature, group) in bySignature.entries.sortedByDescending { it.value.size }.take(3)) {
            Log.i(TAG, "shape x${group.size}: $signature")
            val steps = group[0].size
            for (s in 1 until steps) {
                val durations = group.map { (UniffiTrace.t[it[s]] - UniffiTrace.t[it[s - 1]]) / 1000.0 }.sorted()
                val from = group[0][s - 1]; val to = group[0][s]
                val thread = { e: Int ->
                    val tid = UniffiTrace.tid[e]
                    if (tid == callerTid) "caller" else (threadNames[tid] ?: "tid$tid")
                }
                val cpus = group.groupingBy { UniffiTrace.cpu[it[s]] }.eachCount().entries.sortedByDescending { it.value }.take(3).joinToString(",") { "c${it.key}:${it.value * 100 / group.size}%" }
                Log.i(TAG, "  %-13s -> %-13s  median %8.1fus  p90 %8.1fus   [%s -> %s] %s".format(
                    names[UniffiTrace.ev[from]], names[UniffiTrace.ev[to]],
                    durations[durations.size / 2], durations[durations.size * 9 / 10],
                    thread(from), thread(to), cpus))
            }
        }
    }

    private companion object { const val TAG = "AsyncTrace" }
}
