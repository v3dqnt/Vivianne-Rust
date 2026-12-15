//! Part of `server.rs`.

use super::{AiProvider, Arc, Credential, Mode, Provider, RunRequest};

pub(super) fn mode_of(text: &str) -> Mode {
    match text {
        "auto" => Mode::Auto,
        "plan" => Mode::Plan,
        _ => Mode::Ask,
    }
}

/// The provider for a run: the key this connection sent for it, else the one saved on this machine.
pub(super) fn provider_for(
    request: &RunRequest,
    credential: Option<&Credential>,
) -> Result<Arc<dyn Provider>, String> {
    if let Some(c) = credential.filter(|c| c.provider == request.provider) {
        return Ok(Arc::new(AiProvider::new(
            &request.provider,
            None,
            Some(c.key.clone()),
        )));
    }
    vivianne_providers::env::provider_for(&request.provider)
}
