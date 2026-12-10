//! Port of `dev.johnoreilly.common.viewmodel`: `UiState.kt` and the rules of `UiStateFlows.kt`.
//! The view model classes themselves stay on each platform (Android ViewModel, @Observable, …).

use crate::remote::{Assignment, IssPosition};

/// Port of the sealed class `PersonListUiState`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
pub enum PersonListUiState {
    Loading,
    Error { message: String },
    /// `refreshing` is true while a later sync runs, so the cached list stays usable.
    Success {
        result: Vec<Assignment>,
        #[cfg_attr(feature = "ffi", uniffi(default))]
        refreshing: bool,
    },
}

/// Port of the sealed class `IssPositionUiState`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
pub enum IssPositionUiState {
    Loading,
    Success { position: IssPosition },
}

/// What `personListUiState()` combined in Kotlin: the cached people and the sync flags.
#[derive(Debug, Clone, Default)]
pub(crate) struct SyncState {
    pub people: Vec<Assignment>,
    /// false until the first network fetch has finished, successfully or not
    pub initial_sync_completed: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl SyncState {
    /// The rules of `personListUiState()`: a failed refresh keeps the cached list; only a
    /// failure with nothing cached is an error.
    pub fn ui_state(&self) -> PersonListUiState {
        match (self.people.is_empty(), &self.error) {
            (true, _) if !self.initial_sync_completed => PersonListUiState::Loading,
            (true, Some(message)) => PersonListUiState::Error { message: message.clone() },
            _ => PersonListUiState::Success {
                result: self.people.clone(),
                refreshing: self.loading && self.initial_sync_completed,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_match_ui_state_flows_kt() {
        let person = Assignment {
            craft: "ISS".into(),
            name: "Ada".into(),
            person_image_url: None,
            person_bio: None,
            nationality: String::new(),
        };
        let s = |people: Vec<Assignment>, initial, loading, error: Option<&str>| SyncState {
            people,
            initial_sync_completed: initial,
            loading,
            error: error.map(String::from),
        };
        assert_eq!(s(vec![], false, true, None).ui_state(), PersonListUiState::Loading);
        assert_eq!(s(vec![], true, false, Some("x")).ui_state(), PersonListUiState::Error { message: "x".into() });
        assert_eq!(s(vec![], true, false, None).ui_state(), PersonListUiState::Success { result: vec![], refreshing: false });
        // Loading during the first sync with a cached list is not "refreshing".
        assert_eq!(
            s(vec![person.clone()], false, true, None).ui_state(),
            PersonListUiState::Success { result: vec![person.clone()], refreshing: false }
        );
        assert_eq!(
            s(vec![person.clone()], true, true, Some("x")).ui_state(),
            PersonListUiState::Success { result: vec![person], refreshing: true }
        );
    }
}
