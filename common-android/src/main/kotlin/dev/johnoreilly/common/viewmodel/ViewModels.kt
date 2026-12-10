package dev.johnoreilly.common.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.johnoreilly.common.remote.IssPosition
import dev.johnoreilly.common.repository.PeopleInSpaceRepositoryInterface
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import uniffi.peopleinspace.PersonListUiState

// No typealias for PersonListUiState: Kotlin cannot reach nested classes (Loading, Success)
// through an alias, so callers import the generated type directly.

public class PersonListViewModel(
    private val peopleInSpaceRepository: PeopleInSpaceRepositoryInterface,
) : ViewModel() {

    public val uiState: StateFlow<PersonListUiState> = peopleInSpaceRepository.personListUiState()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), PersonListUiState.Loading)

    public fun refresh() {
        viewModelScope.launch {
            peopleInSpaceRepository.fetchAndStorePeople()
        }
    }
}

public class ISSPositionViewModel(
    peopleInSpaceRepository: PeopleInSpaceRepositoryInterface,
) : ViewModel() {

    public val position: StateFlow<IssPosition> = peopleInSpaceRepository.pollISSPosition()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), IssPosition(0.0, 0.0))
}
