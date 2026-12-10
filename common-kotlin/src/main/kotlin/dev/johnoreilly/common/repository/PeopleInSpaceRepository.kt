package dev.johnoreilly.common.repository

import dev.johnoreilly.common.remote.Assignment
import dev.johnoreilly.common.remote.IssPosition
import dev.johnoreilly.common.remote.OrbitPoint
import uniffi.peopleinspace.PersonListUiState
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.channels.BufferOverflow
import uniffi.peopleinspace.IssPositionObserver
import uniffi.peopleinspace.PersonListObserver

/**
 * Same role as before the migration. The three sync StateFlows (initial sync, loading, error)
 * are gone: they only fed the list-state rules, and those rules now live in the Rust core,
 * which hands back the finished [PersonListUiState].
 */
public interface PeopleInSpaceRepositoryInterface {
    public fun personListUiState(): Flow<PersonListUiState>
    public fun fetchPeopleAsFlow(): Flow<List<Assignment>>
    public fun pollISSPosition(): Flow<IssPosition>
    public suspend fun fetchISSFuturePosition(): List<OrbitPoint>
    public suspend fun fetchAndStorePeople()
}

/** Turns the core's observer callbacks into cold Flows; collecting starts, cancelling stops. */
public class RustPeopleInSpaceRepository(
    private val core: uniffi.peopleinspace.PeopleInSpaceRepository,
) : PeopleInSpaceRepositoryInterface {

    override fun personListUiState(): Flow<PersonListUiState> = callbackFlow {
        val subscription = core.observePersonList(object : PersonListObserver {
            override fun onState(state: PersonListUiState) {
                trySend(state)
            }
        })
        awaitClose { subscription.close() }
    }.buffer(capacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    override fun fetchPeopleAsFlow(): Flow<List<Assignment>> =
        personListUiState().map { core.people() }.distinctUntilChanged()

    override fun pollISSPosition(): Flow<IssPosition> = callbackFlow {
        val subscription = core.observeIssPosition(object : IssPositionObserver {
            override fun onPosition(position: IssPosition) {
                trySend(position)
            }
        })
        // close() releases the Rust Subscription, whose Drop aborts the polling task.
        awaitClose { subscription.close() }
    }.buffer(capacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    override suspend fun fetchISSFuturePosition(): List<OrbitPoint> = core.fetchIssFuturePositions()

    override suspend fun fetchAndStorePeople() {
        core.refresh()
    }
}
