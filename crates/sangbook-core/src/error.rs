use serde::Serialize;

/// Every failure the core can report, with a stable machine-readable code.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the ledger is locked; unlock it with your passphrase or recovery key")]
    Locked,
    #[error("no ledger exists in this data folder yet")]
    NotSetUp,
    #[error("a ledger already exists in this data folder")]
    AlreadySetUp,
    #[error("that passphrase or recovery key does not unlock this ledger")]
    BadCredentials,
    #[error("{0} not found")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Blocked(String),
    #[error("{0}")]
    Conflict(String),
    #[error("rules: {0}")]
    Rules(String),
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("encryption: {0}")]
    Crypto(String),
    #[error("scale: {0}")]
    Scale(String),
    #[error("network: {0}")]
    Net(String),
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Locked => "LOCKED",
            Error::NotSetUp => "NOT_SET_UP",
            Error::AlreadySetUp => "ALREADY_SET_UP",
            Error::BadCredentials => "BAD_CREDENTIALS",
            Error::NotFound(_) => "NOT_FOUND",
            Error::Invalid(_) => "INVALID",
            Error::Blocked(_) => "BLOCKED",
            Error::Conflict(_) => "CONFLICT",
            Error::Rules(_) => "RULES",
            Error::Db(_) => "DB",
            Error::Io(_) => "IO",
            Error::Json(_) => "DATA",
            Error::Crypto(_) => "CRYPTO",
            Error::Scale(_) => "SCALE",
            Error::Net(_) => "NET",
            Error::UnknownCommand(_) => "UNKNOWN_COMMAND",
        }
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        Error::Invalid(msg.into())
    }

    pub fn not_found(what: impl Into<String>) -> Self {
        Error::NotFound(what.into())
    }
}

/// The serialisable form of an [`Error`], as the UI receives it.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        ApiError { code: e.code().to_string(), message: e.to_string() }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
