//! The advisor: a second model, on its own endpoint, for the work a small
//! session model shouldn't be left to do alone. It is set in the user's own
//! settings (`advisor`); a project file cannot name it. Unset, nothing here
//! changes a request.
//!
//! Two things use it: the `review` gate's reviewer, and any helper whose
//! agent file says `model: advisor`. Spend is counted like the session's
//! own (usage records every reply by model against `max_budget_usd`).

use super::*;
use std::sync::Arc;

/// What a helper's `model:` says to mean "the advisor".
pub(crate) const ADVISOR_MODEL: &str = "advisor";

struct State {
    /// Session settings with the advisor's endpoint and model laid over them.
    settings: Option<config::Settings>,
    built: Option<Result<Arc<Provider>, String>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    settings: None,
    built: None,
});

/// Installs the advisor from the session's settings (or clears it). The
/// provider is built on first use, so a session that never reviews and never
/// delegates to it asks nothing of its server.
pub fn set_advisor(s: &config::Settings) {
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    st.built = None;
    st.settings = s.advisor.as_ref().map(|a| {
        let mut o = s.clone();
        o.provider = a.provider.clone();
        o.model = a.model.clone();
        o.base_url = a.base_url.clone();
        o.context_tokens = a.context_tokens;
        o.endpoints.clear();
        o.advisor = None;
        o
    });
}

/// The advisor's provider: None when none is set, or when it can't be built
/// (said once, as a notice, and the work stays on the session's model).
pub(crate) fn provider() -> Option<Arc<Provider>> {
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let settings = st.settings.clone()?;
    if st.built.is_none() {
        let r = crate::build_provider(&settings).map(Arc::new);
        if let Err(why) = &r {
            report::notice(&format!(
                "  ⚠ the advisor model is not available ({why}); its work stays on the session's model"
            ));
        }
        st.built = Some(r);
    }
    st.built.as_ref().and_then(|r| r.as_ref().ok().cloned())
}

/// The provider a helper runs on when its agent file says `model: advisor`:
/// the advisor, or None to stay on the session's.
pub(crate) fn for_model(model: &str) -> Option<Arc<Provider>> {
    model
        .eq_ignore_ascii_case(ADVISOR_MODEL)
        .then(provider)
        .flatten()
}
