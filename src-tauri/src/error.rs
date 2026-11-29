// Errors sent to the UI as { code, detail }. The UI maps `code` to a translated message.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("network error: {0}")]
    Network(String),
    #[error("login timed out")]
    Timeout,
    #[error("login cancelled: {0}")]
    Cancelled(String),
    #[error("microsoft error: {0}")]
    Microsoft(String),
    #[error("xbox error XErr={0}")]
    Xbox(u64),
    #[error("app id not approved by Mojang yet")]
    AppNotApproved,
    #[error("account does not own the game")]
    NoGame,
    #[error("account has no Minecraft profile")]
    NoProfile,
    #[error("storage error: {0}")]
    Storage(String),
    #[error("account not found")]
    AccountNotFound,
    #[error("{0}")]
    Other(String),
}

impl AppError {
    fn code(&self) -> &'static str {
        match self {
            AppError::Network(_) => "network",
            AppError::Timeout => "timeout",
            AppError::Cancelled(_) => "cancelled",
            AppError::Microsoft(_) => "microsoft",
            AppError::Xbox(2148916233) => "xbox_no_account",
            AppError::Xbox(2148916235) => "xbox_region",
            AppError::Xbox(2148916236) | AppError::Xbox(2148916237) => "xbox_adult_verify",
            AppError::Xbox(2148916238) => "xbox_child",
            AppError::Xbox(_) => "xbox",
            AppError::AppNotApproved => "app_not_approved",
            AppError::NoGame => "no_game",
            AppError::NoProfile => "no_profile",
            AppError::Storage(_) => "storage",
            AppError::AccountNotFound => "account_not_found",
            AppError::Other(_) => "other",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("detail", &self.to_string())?;
        st.end()
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        // Include the cause chain (TLS, DNS, connection reset...) for useful messages.
        let mut msg = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            msg.push_str(": ");
            msg.push_str(&s.to_string());
            src = s.source();
        }
        AppError::Network(msg)
    }
}

pub type AppResult<T> = Result<T, AppError>;
