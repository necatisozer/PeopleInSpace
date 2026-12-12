package dev.johnoreilly.common.di

import android.content.Context
import dev.johnoreilly.common.viewmodel.ISSPositionViewModel
import dev.johnoreilly.common.viewmodel.PersonListViewModel
import org.koin.core.KoinApplication
import org.koin.core.context.startKoin
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.KoinAppDeclaration
import org.koin.dsl.module

/** Same file name as the KMP build used, so an existing install keeps its cache. */
private const val DATABASE_NAME = "peopleinspace-v3.db"
private const val LEGACY_DATABASE_NAME = "peopleinspace.db"

private val androidModule = module {
    viewModel { PersonListViewModel(get()) }
    viewModel { ISSPositionViewModel(get()) }
}

/** Kept with the KMP signature so the apps' start-up code does not change. */
public fun initKoin(enableNetworkLogs: Boolean = false, appDeclaration: KoinAppDeclaration? = null): KoinApplication =
    startKoin {
        appDeclaration?.invoke(this)
        modules(
            commonModule {
                val context: Context = get()
                context.deleteDatabase(LEGACY_DATABASE_NAME)
                context.getDatabasePath(DATABASE_NAME).path
            },
            androidModule,
        )
    }
