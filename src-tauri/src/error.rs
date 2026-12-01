use serde::Serialize;

/// Every failure the UI can show. Serialized as `{ kind, message }`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Riot Client is not installed (or could not be found).")]
    ClientNotInstalled,
    #[error("Riot Client did not respond. Try closing it and switching again.")]
    ClientNotResponding,
    #[error("A game is running. Close it before switching accounts.")]
    GameRunning,
    #[error("Wrong username or password for this account.")]
    InvalidCredentials,
    #[error("This account needs a 2FA code. Enter it in the Riot Client window.")]
    MultifactorRequired,
    #[error("Too many sign-in attempts. Wait a few minutes and try again.")]
    RateLimited,
    #[error("Sign-in did not finish in time. If Riot shows a captcha, complete it in the Riot Client window and try again.")]
    VerifyTimeout,
    #[error("Signed in, but as a different account ({0}). Check the saved username.")]
    WrongAccount(String),
    #[error("Could not sign in through the Riot Client ({0}). A client update may have changed its login page.")]
    RendererFailed(String),
    #[error("Switch cancelled.")]
    Cancelled,
    #[error("Signed in, but this account is banned from League/TFT {0}. The game was not launched.")]
    Banned(String),
    #[error("Account not found.")]
    AccountNotFound,
    #[error("Wrong PIN.")]
    WrongPin,
    #[error("Secure storage error: {0}")]
    Vault(String),
    #[error("{0}")]
    Unknown(String),
}

impl AppError {
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::ClientNotInstalled => "ClientNotInstalled",
            AppError::ClientNotResponding => "ClientNotResponding",
            AppError::GameRunning => "GameRunning",
            AppError::InvalidCredentials => "InvalidCredentials",
            AppError::MultifactorRequired => "MultifactorRequired",
            AppError::RateLimited => "RateLimited",
            AppError::VerifyTimeout => "VerifyTimeout",
            AppError::WrongAccount(_) => "WrongAccount",
            AppError::RendererFailed(_) => "RendererFailed",
            AppError::Cancelled => "Cancelled",
            AppError::Banned(_) => "Banned",
            AppError::AccountNotFound => "AccountNotFound",
            AppError::WrongPin => "WrongPin",
            AppError::Vault(_) => "Vault",
            AppError::Unknown(_) => "Unknown",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Unknown(e.to_string())
    }
}

impl From<keyring::Error> for AppError {
    fn from(e: keyring::Error) -> Self {
        AppError::Vault(e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
