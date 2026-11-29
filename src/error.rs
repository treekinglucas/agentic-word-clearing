//! Every error the program can print, with its identifier and exit code.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

/// Exit code for an error identifier.
pub fn exit_for(code: &str) -> i32 {
    match code {
        "E01" | "E02" | "E03" | "E04" | "E05" | "E06" | "E21" | "E22" | "E24" => 2,
        "E10" => 3,
        "E40" => 4,
        "E11" | "E20" | "E23" | "E30" | "E31" | "E32" | "E33" | "E34" | "E35" | "E36"
        | "E37" | "E38" | "E39" | "E50" | "E51" => 5,
        "EPIPE" => 0,
        _ => 1,
    }
}

#[derive(Debug, Clone)]
pub struct AwcError {
    pub code: &'static str,
    pub message: String,
}

impl AwcError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        AwcError {
            code,
            message: message.into(),
        }
    }

    pub fn exit(&self) -> i32 {
        exit_for(self.code)
    }

    /// A closed stdout: the program ends quietly with exit 0.
    pub fn broken_pipe() -> Self {
        AwcError {
            code: "EPIPE",
            message: String::new(),
        }
    }

    pub fn is_broken_pipe(&self) -> bool {
        self.code == "EPIPE"
    }
}

pub type AwcResult<T> = Result<T, AwcError>;
