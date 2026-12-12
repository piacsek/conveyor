use std::any::Any;
use std::time::SystemTime;
use std::{fmt, io};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    ProgramMissing,
    RateLimited,
    NotSignedIn,
    Offline,
    TimedOut,
    Crashed,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unanswered {
    pub program: &'static str,
    pub aftermath: &'static str,
    pub secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    kind: FailureKind,
    message: String,
    unanswered: Option<Unanswered>,
    reset: Option<SystemTime>,
}

impl Failure {
    pub fn said_by_gh(message: String) -> Self {
        let kind = if message.to_lowercase().contains("rate limit") {
            FailureKind::RateLimited
        } else if message.contains("gh auth login") || message.contains("HTTP 401") {
            FailureKind::NotSignedIn
        } else if message.contains("error connecting to") || message.contains("dial tcp") {
            FailureKind::Offline
        } else {
            FailureKind::Other
        };
        Self {
            kind,
            message,
            unanswered: None,
            reset: None,
        }
    }

    pub(crate) fn of(kind: FailureKind, message: String) -> Self {
        Self {
            kind,
            message,
            unanswered: None,
            reset: None,
        }
    }

    pub fn timed_out(message: String) -> Self {
        Self {
            kind: FailureKind::TimedOut,
            message,
            unanswered: None,
            reset: None,
        }
    }

    pub fn unanswered(aftermath: &'static str, secs: u64) -> Self {
        Self::unanswered_by(
            "gh",
            aftermath,
            secs,
            format!("{aftermath}: no answer in {secs}s"),
        )
    }

    pub fn unanswered_by(
        program: &'static str,
        aftermath: &'static str,
        secs: u64,
        message: String,
    ) -> Self {
        Self {
            reset: None,
            unanswered: Some(Unanswered {
                program,
                aftermath,
                secs,
            }),
            ..Self::timed_out(message)
        }
    }

    pub fn crashed(payload: &(dyn Any + Send)) -> Self {
        let said = crate::crash::said(payload);
        Self {
            kind: FailureKind::Crashed,
            message: format!("crashed: {said}"),
            unanswered: None,
            reset: None,
        }
    }

    pub fn kind(&self) -> FailureKind {
        self.kind
    }

    pub fn unanswered_write(&self) -> Option<Unanswered> {
        self.unanswered
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn resetting_at(self, at: SystemTime) -> Self {
        Self {
            reset: Some(at),
            ..self
        }
    }

    pub fn resets_at(&self) -> Option<SystemTime> {
        self.reset
    }

    pub fn reworded(self, message: String) -> Self {
        Self { message, ..self }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            kind: FailureKind::Other,
            message,
            unanswered: None,
            reset: None,
        }
    }
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Self {
        let kind = if err.kind() == io::ErrorKind::NotFound {
            FailureKind::ProgramMissing
        } else {
            FailureKind::Other
        };
        Self {
            kind,
            message: err.to_string(),
            unanswered: None,
            reset: None,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
