package dev.johnoreilly

import dev.johnoreilly.common.di.initKoin
import uniffi.peopleinspace.PeopleInSpaceApi

/** Small JVM entry point (was `Main.kt` in the KMP jvmMain): prints the people in space. */
public suspend fun main() {
    val koin = initKoin(enableNetworkLogs = true).koin
    val api = koin.get<PeopleInSpaceApi>()
    println(api.fetchPeople())
}
