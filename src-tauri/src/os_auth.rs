//! "Forgot PIN?": ask the computer's own login to confirm the owner (Windows Hello or the
//! Windows account password; Touch ID or the Mac login password).

use crate::error::{AppError, AppResult};
use robius_authentication::{AndroidText, BiometricStrength, Context, PolicyBuilder, Text, WindowsText};
use std::sync::Mutex;

pub async fn confirm_owner(reason: &str) -> AppResult<()> {
    let fail = |e: String| AppError::OsAuthFailed(e);
    let policy = PolicyBuilder::new()
        .biometrics(Some(BiometricStrength::Strong))
        .password(true)
        .build()
        .ok_or_else(|| fail("not supported on this system".into()))?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = Mutex::new(Some(tx));
    let text = Text {
        android: AndroidText { title: "SwitchDeck", subtitle: None, description: None },
        apple: reason,
        windows: WindowsText::new_truncated("SwitchDeck", reason),
    };
    Context::new(())
        .authenticate(text, &policy, move |result| {
            if let Some(tx) = tx.lock().unwrap().take() {
                let _ = tx.send(result);
            }
        })
        .map_err(|e| fail(format!("{e:?}")))?;
    match rx.await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(fail(format!("{e:?}"))),
        Err(_) => Err(fail("no answer".into())),
    }
}
