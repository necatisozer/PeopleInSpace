import sys
p=sys.argv[1]; s=open(p).read()
def rep(old,new):
    global s
    assert s.count(old)==1,(old[:80],s.count(old))
    s=s.replace(old,new)
rep('''import Foundation
''','''import Foundation
import Darwin

// TEMPORARY trace points for measuring the async bridge.
public enum UniffiTrace {
    static let cap = 1 << 20
    nonisolated(unsafe) static let ev = UnsafeMutablePointer<Int32>.allocate(capacity: cap)
    nonisolated(unsafe) static let t = UnsafeMutablePointer<UInt64>.allocate(capacity: cap)
    nonisolated(unsafe) static let tid = UnsafeMutablePointer<UInt32>.allocate(capacity: cap)
    nonisolated(unsafe) static let qos = UnsafeMutablePointer<UInt32>.allocate(capacity: cap)
    nonisolated(unsafe) static var idx = 0
    nonisolated(unsafe) static var on = false
    nonisolated(unsafe) static var names: [UInt32: String] = [:]
    nonisolated(unsafe) static let lock: UnsafeMutablePointer<os_unfair_lock> = {
        let p = UnsafeMutablePointer<os_unfair_lock>.allocate(capacity: 1); p.initialize(to: os_unfair_lock()); return p
    }()
    @inline(__always) static func mark(_ e: Int32) {
        if !on { return }
        let me = pthread_mach_thread_np(pthread_self())
        os_unfair_lock_lock(lock)
        let i = idx; idx += 1
        if names[me] == nil {
            var buf = [CChar](repeating: 0, count: 64)
            pthread_getname_np(pthread_self(), &buf, 64)
            names[me] = String(cString: buf)
        }
        os_unfair_lock_unlock(lock)
        if i < cap { ev[i] = e; t[i] = clock_gettime_nsec_np(CLOCK_UPTIME_RAW); tid[i] = me; qos[i] = qos_class_self().rawValue }
    }
}

final class UniffiTraceTransport: HttpTransport, @unchecked Sendable {
    let body: Data
    init(body: Data) { self.body = body }
    func send(request: HttpRequest) async throws -> HttpResponse { HttpResponse(status: 200, body: body) }
}

/// Runs the same loop as the Android AsyncTraceTest and writes the raw events as CSV.
public func uniffiRunTrace() async -> String {
    let bio = String(repeating: "Astronaut and engineer. ", count: 10)
    let people = (1...10).map { i in
        "{\\"craft\\":\\"ISS\\",\\"name\\":\\"Person \\(i)\\",\\"personImageUrl\\":\\"https://example.com/p/\\(i).jpg\\",\\"personBio\\":\\"\\(bio)\\",\\"nationality\\":\\"Earth\\"}"
    }.joined(separator: ",")
    let json = "{\\"message\\":\\"success\\",\\"number\\":10,\\"people\\":[\\(people)]}"
    let repository = try! PeopleInSpaceRepository(dbPath: ":memory:", transport: UniffiTraceTransport(body: Data(json.utf8)))
    await repository.refresh()
    precondition(repository.people().count == 10)
    for _ in 0..<3000 { await repository.refresh() }
    UniffiTrace.idx = 0
    UniffiTrace.on = true
    for _ in 0..<2000 {
        UniffiTrace.mark(0)
        await repository.refresh()
        UniffiTrace.mark(13)
    }
    UniffiTrace.on = false
    var out = "ev,t,tid,qos\\n"
    for i in 0..<min(UniffiTrace.idx, UniffiTrace.cap) {
        out += "\\(UniffiTrace.ev[i]),\\(UniffiTrace.t[i]),\\(UniffiTrace.tid[i]),\\(UniffiTrace.qos[i])\\n"
    }
    for (k, v) in UniffiTrace.names { out += "name,\\(k),\\(v),0\\n" }
    let url = FileManager.default.temporaryDirectory.appendingPathComponent("trace.csv")
    try! out.write(to: url, atomically: true, encoding: .utf8)
    return url.path
}
''')
rep('''        pollResult = await withUnsafeContinuation {
            pollFunc(
                rustFuture,
                { handle, pollResult in
                    uniffiFutureContinuationCallback(handle: handle, pollResult: pollResult)
                },
                uniffiContinuationHandleMap.insert(obj: $0)
            )
        }
''','''        pollResult = await withUnsafeContinuation {
            UniffiTrace.mark(1)
            pollFunc(
                rustFuture,
                { handle, pollResult in
                    uniffiFutureContinuationCallback(handle: handle, pollResult: pollResult)
                },
                uniffiContinuationHandleMap.insert(obj: $0)
            )
            UniffiTrace.mark(2)
        }
        UniffiTrace.mark(4)
''')
rep('''    return try liftFunc(makeRustCall(
        { completeFunc(rustFuture, $0) },
        errorHandler: errorHandler
    ))
}''','''    let r = try makeRustCall(
        { completeFunc(rustFuture, $0) },
        errorHandler: errorHandler
    )
    UniffiTrace.mark(5)
    return try liftFunc(r)
}''')
rep('''fileprivate func uniffiFutureContinuationCallback(handle: UInt64, pollResult: Int8) {
''','''fileprivate func uniffiFutureContinuationCallback(handle: UInt64, pollResult: Int8) {
    UniffiTrace.mark(3)
''')
rep('''    let task = Task {
        // See the note in uniffiTraitInterfaceCallAsync for details on `handleSuccess` and
        // `handleError`.
        var callResult: T
        do {
            callResult = try await makeCall()''','''    let task = Task {
        UniffiTrace.mark(9)
        // See the note in uniffiTraitInterfaceCallAsync for details on `handleSuccess` and
        // `handleError`.
        var callResult: T
        do {
            callResult = try await makeCall()
            UniffiTrace.mark(10)''')
rep('''            let makeCall = {
                () async throws -> HttpResponse in
                guard let uniffiObj = try? FfiConverterTypeHttpTransport.handleMap.get(handle: uniffiHandle) else {
                    throw UniffiInternalError.unexpectedStaleHandle
                }
                return try await uniffiObj.send(
                     request: try FfiConverterTypeHttpRequest_lift(request)
                )
            }

            let uniffiHandleSuccess = { (returnValue: HttpResponse) in
                uniffiFutureCallback(
                    uniffiCallbackData,
                    UniffiForeignFutureResultRustBuffer(
                        returnValue: FfiConverterTypeHttpResponse_lower(returnValue),
                        callStatus: RustCallStatus()
                    )
                )
            }''','''            UniffiTrace.mark(7)
            let makeCall = {
                () async throws -> HttpResponse in
                guard let uniffiObj = try? FfiConverterTypeHttpTransport.handleMap.get(handle: uniffiHandle) else {
                    throw UniffiInternalError.unexpectedStaleHandle
                }
                let lifted = try FfiConverterTypeHttpRequest_lift(request)
                UniffiTrace.mark(19)
                return try await uniffiObj.send(
                     request: lifted
                )
            }

            let uniffiHandleSuccess = { (returnValue: HttpResponse) in
                let lowered = FfiConverterTypeHttpResponse_lower(returnValue)
                UniffiTrace.mark(16)
                uniffiFutureCallback(
                    uniffiCallbackData,
                    UniffiForeignFutureResultRustBuffer(
                        returnValue: lowered,
                        callStatus: RustCallStatus()
                    )
                )
                UniffiTrace.mark(12)
            }''')
rep('''                lowerError: FfiConverterTypeCoreError_lower,
                droppedCallback: uniffiOutDroppedCallback
            )
        }''','''                lowerError: FfiConverterTypeCoreError_lower,
                droppedCallback: uniffiOutDroppedCallback
            )
            UniffiTrace.mark(8)
        }''')
open(p,'w').write(s); print("swift traced")
