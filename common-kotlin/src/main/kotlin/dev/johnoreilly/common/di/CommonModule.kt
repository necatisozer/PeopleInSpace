package dev.johnoreilly.common.di

import dev.johnoreilly.common.remote.OkHttpTransport
import dev.johnoreilly.common.repository.PeopleInSpaceRepositoryInterface
import dev.johnoreilly.common.repository.RustPeopleInSpaceRepository
import okhttp3.OkHttpClient
import org.koin.core.module.Module
import org.koin.core.scope.Scope
import org.koin.dsl.module
import uniffi.peopleinspace.AstroviewerApi
import uniffi.peopleinspace.HttpTransport
import uniffi.peopleinspace.PeopleInSpaceApi
import uniffi.peopleinspace.PeopleInSpaceRepository

/** Path for an in-memory database, as the KMP JVM build used. */
public const val IN_MEMORY_DATABASE: String = ":memory:"

/**
 * The shared definitions every platform's Koin graph includes; [databasePath] is the
 * platform part (a file on Android, memory on the JVM).
 */
public fun commonModule(databasePath: Scope.() -> String): Module = module {
    // Retries belong to the Rust core; OkHttp's own silent retry would double them.
    single { OkHttpClient.Builder().retryOnConnectionFailure(false).build() }
    single<HttpTransport> { OkHttpTransport(get()) }
    single { PeopleInSpaceApi(get<HttpTransport>()) }
    single { AstroviewerApi(get<HttpTransport>()) }
    single { PeopleInSpaceRepository(databasePath(), get<HttpTransport>()) }
    single<PeopleInSpaceRepositoryInterface> { RustPeopleInSpaceRepository(get()) }
}
