package dev.johnoreilly.peopleinspace

// TEMPORARY: the AsyncTraceTest loop, run inside the foreground app for a fair iOS comparison.
import android.content.Context
import android.util.Log
import kotlinx.coroutines.runBlocking
import uniffi.peopleinspace.HttpRequest
import uniffi.peopleinspace.HttpResponse
import uniffi.peopleinspace.HttpTransport
import uniffi.peopleinspace.PeopleInSpaceRepository
import uniffi.peopleinspace.UniffiTrace
import java.io.File

private class TraceTransport(private val body: ByteArray) : HttpTransport {
    override suspend fun send(request: HttpRequest) = HttpResponse(status = 200u, body = body)
}

@Volatile private var spinning = true

fun runFfiTrace(context: Context, spinners: Int = 0) {
    repeat(spinners) {
        kotlin.concurrent.thread(isDaemon = true, priority = Thread.MIN_PRIORITY, name = "spin$it") {
            android.os.Process.setThreadPriority(19)
            var x = 0L
            while (spinning) x++
        }
    }
    val bio = "Astronaut and engineer. ".repeat(10)
    val people = (1..10).joinToString(",") { i ->
        """{"craft":"ISS","name":"Person $i","personImageUrl":"https://example.com/p/$i.jpg",""" +
            """"personBio":"$bio","nationality":"Earth"}"""
    }
    val json = """{"message":"success","number":10,"people":[$people]}""".toByteArray()
    val repository = PeopleInSpaceRepository(":memory:", TraceTransport(json))
    runBlocking { repository.refresh() }
    check(repository.people().size == 10)
    repeat(3000) { runBlocking { repository.refresh() } }
    UniffiTrace.idx.set(0)
    UniffiTrace.on = true
    repeat(2000) {
        UniffiTrace.mark(0)
        runBlocking { repository.refresh() }
        UniffiTrace.mark(13)
    }
    UniffiTrace.on = false
    spinning = false
    val n = UniffiTrace.idx.get()
    val names = Thread.getAllStackTraces().keys.associate { it.id to it.name }
    val out = StringBuilder("ev,t,tid,cpu\n")
    for (i in 0 until n) out.append("${UniffiTrace.ev[i]},${UniffiTrace.t[i]},${UniffiTrace.tid[i]},${UniffiTrace.cpu[i]}\n")
    for ((id, name) in names) out.append("name,$id,$name,0\n")
    out.append("caller,${Thread.currentThread().id},caller,0\n")
    File(context.getExternalFilesDir(null), "trace.csv").writeText(out.toString())
    repository.close()
    Log.i("AsyncTrace", "FFI_TRACE_DONE spinners=$spinners")
}
