import sys
p=sys.argv[1]; s=open(p).read()
def rep(old,new,count=1):
    global s
    n=s.count(old)
    assert n==count,(old,n)
    s=s.replace(old,new)
trace='''
object UniffiTrace {
    const val CAP = 1 shl 20
    @JvmField val ev = IntArray(CAP)
    @JvmField val t = LongArray(CAP)
    @JvmField val tid = LongArray(CAP)
    @JvmField val idx = java.util.concurrent.atomic.AtomicInteger(0)
    @JvmField @Volatile var on = false
    @JvmStatic fun mark(e: Int) {
        if (!on) return
        val i = idx.getAndIncrement()
        if (i < CAP) { ev[i] = e; t[i] = System.nanoTime(); tid[i] = Thread.currentThread().id }
    }
}

// Async support
'''
rep('\n// Async support\n', trace)
rep('''    override fun callback(data: Long, pollResult: Byte) {
        uniffiContinuationHandleMap''','''    override fun callback(data: Long, pollResult: Byte) {
        UniffiTrace.mark(3)
        uniffiContinuationHandleMap''')
rep('''            val pollResult = suspendCancellableCoroutine<Byte> { continuation ->
                pollFunc(
                    rustFuture,
                    uniffiRustFutureContinuationCallbackImpl,
                    uniffiContinuationHandleMap.insert(continuation)
                )
            }
''','''            val pollResult = suspendCancellableCoroutine<Byte> { continuation ->
                UniffiTrace.mark(1)
                pollFunc(
                    rustFuture,
                    uniffiRustFutureContinuationCallbackImpl,
                    uniffiContinuationHandleMap.insert(continuation)
                )
                UniffiTrace.mark(2)
            }
            UniffiTrace.mark(4)
''')
rep('''        return liftFunc(
            uniffiRustCallWithError(errorHandler, { status -> completeFunc(rustFuture, status) })
        )
    } finally {
        freeFunc(rustFuture)
    }''','''        val r = uniffiRustCallWithError(errorHandler, { status -> completeFunc(rustFuture, status) })
        UniffiTrace.mark(5)
        return liftFunc(r).also { UniffiTrace.mark(15) }
    } finally {
        freeFunc(rustFuture)
        UniffiTrace.mark(6)
    }''')
rep('''    val job = GlobalScope.launch coroutineBlock@ {
        // See the note in uniffiTraitInterfaceCallAsync for details on `handleSuccess` and
        // `handleError`.
        val callResult = try {
            makeCall()''','''    val job = GlobalScope.launch coroutineBlock@ {
        UniffiTrace.mark(9)
        // See the note in uniffiTraitInterfaceCallAsync for details on `handleSuccess` and
        // `handleError`.
        val callResult = try {
            makeCall().also { UniffiTrace.mark(10) }''')
rep('''            uniffiTraitInterfaceCallAsyncWithError(
                makeCall,
                uniffiHandleSuccess,
                uniffiHandleError,
                { e: CoreException -> FfiConverterTypeCoreError.lower(e) },
                uniffiOutDroppedCallback
            )
        }''','''            uniffiTraitInterfaceCallAsyncWithError(
                makeCall,
                uniffiHandleSuccess,
                uniffiHandleError,
                { e: CoreException -> FfiConverterTypeCoreError.lower(e) },
                uniffiOutDroppedCallback
            )
            UniffiTrace.mark(8)
        }''')
rep('''            val uniffiObj = FfiConverterTypeHttpTransport.handleMap.get(uniffiHandle)''','''            UniffiTrace.mark(7)
            val uniffiObj = FfiConverterTypeHttpTransport.handleMap.get(uniffiHandle)''')
rep('''                uniffiResult.write()
                uniffiFutureCallback.callback(uniffiCallbackData, uniffiResult)
            }''','''                uniffiResult.write()
                UniffiTrace.mark(11)
                uniffiFutureCallback.callback(uniffiCallbackData, uniffiResult)
                UniffiTrace.mark(12)
            }''')
open(p,'w').write(s)
print("traced")
