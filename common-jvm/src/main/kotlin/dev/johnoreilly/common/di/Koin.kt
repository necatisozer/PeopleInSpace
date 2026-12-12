package dev.johnoreilly.common.di

import org.koin.core.KoinApplication
import org.koin.core.context.startKoin
import org.koin.dsl.KoinAppDeclaration

/**
 * Same signature as the KMP `initKoin`, so the JVM apps' start-up code does not change.
 * The JVM build kept the people list in memory, and still does.
 */
public fun initKoin(enableNetworkLogs: Boolean = false, appDeclaration: KoinAppDeclaration? = null): KoinApplication =
    startKoin {
        appDeclaration?.invoke(this)
        modules(commonModule { IN_MEMORY_DATABASE })
    }
