#[derive(Debug, thiserror::Error)]
#[cfg_attr(feature = "ffi", derive(uniffi::Error))]
pub enum CoreError {
    // Field names avoid `message`: in Kotlin it clashes with `Exception.message`.
    #[error("network error: {reason}")]
    Network { reason: String },
    #[error("request timed out")]
    Timeout,
    #[error("HTTP {status}")]
    Http { status: u16, retry_after_secs: Option<u64> },
    #[error("could not decode response: {reason}")]
    Decode { reason: String },
    #[error("database error: {reason}")]
    Database { reason: String },
    #[error("unexpected error in platform callback")]
    Unexpected,
}

#[cfg(feature = "ffi")]
impl From<uniffi::UnexpectedUniFFICallbackError> for CoreError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Unexpected
    }
}

impl From<db::Error> for CoreError {
    fn from(e: db::Error) -> Self {
        Self::Database { reason: e.to_string() }
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        Self::Decode { reason: e.to_string() }
    }
}
