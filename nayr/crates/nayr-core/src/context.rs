//! Engine context: process-wide defaults, capabilities, last error.
//!
//! The engine functions themselves are stateless and pure; `nayr_initialize`
//! installs the default limits and profile selection that the SDK helpers use
//! when a caller does not pass an explicit configuration. Nothing here is
//! required to run a local encode/decode (spec §2.7, §2.8).

use crate::error::{err, ErrorCode, NayrError, NayrResult};
use crate::limits::Limits;
use crate::version::{IMPL_VERSION, PROTOCOL_NAME};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreConfig {
    pub limits: Limits,
}

impl Default for CoreConfig {
    fn default() -> Self {
        CoreConfig { limits: Limits::default() }
    }
}

impl CoreConfig {
    pub fn validate(&self) -> NayrResult<()> {
        self.limits.validate()
    }
}

/// Honest capability report (spec §2.6, §2.10). A `false` here means the
/// feature is not implemented in this build and calling it returns
/// `NOT_IMPLEMENTED` with the phase that will deliver it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub protocol: &'static str,
    pub impl_version: &'static str,
    pub profiles: &'static [&'static str],
    pub static_encode: bool,
    pub static_decode: bool,
    pub sequential_transfer: bool,
    pub interactive_sessions: bool,
    pub bidirectional_sessions: bool,
    pub authenticated_sessions: bool,
    pub compression: bool,
    pub encryption: bool,
    pub c_abi: bool,
    pub wasm: bool,
    pub android_app: bool,
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        protocol: PROTOCOL_NAME,
        impl_version: IMPL_VERSION,
        profiles: &["NVGF-STATIC-1"],
        static_encode: true,
        static_decode: true,
        sequential_transfer: true,
        interactive_sessions: true,
        bidirectional_sessions: true,
        authenticated_sessions: true,
        compression: false,
        encryption: true,
        c_abi: false,
        wasm: false,
        android_app: false,
    }
}

struct CoreState {
    config: CoreConfig,
    last_error: Option<NayrError>,
}

static STATE: Mutex<Option<CoreState>> = Mutex::new(None);

pub fn initialize(config: CoreConfig) -> NayrResult<()> {
    config.validate()?;
    let mut guard = STATE.lock().map_err(|_| NayrError::new(ErrorCode::InvalidConfig, "core state poisoned"))?;
    if guard.is_some() {
        return err(ErrorCode::AlreadyInitialized, "nayr_initialize called twice; call nayr_shutdown first");
    }
    *guard = Some(CoreState { config, last_error: None });
    Ok(())
}

pub fn shutdown() -> NayrResult<()> {
    let mut guard = STATE.lock().map_err(|_| NayrError::new(ErrorCode::InvalidConfig, "core state poisoned"))?;
    *guard = None;
    Ok(())
}

pub fn is_initialized() -> bool {
    match STATE.lock() {
        Ok(g) => g.is_some(),
        Err(_) => false,
    }
}

pub fn config() -> CoreConfig {
    match STATE.lock() {
        Ok(g) => match g.as_ref() {
            Some(s) => s.config,
            None => CoreConfig::default(),
        },
        Err(_) => CoreConfig::default(),
    }
}

pub fn set_last_error(e: NayrError) {
    if let Ok(mut g) = STATE.lock() {
        if let Some(s) = g.as_mut() {
            s.last_error = Some(e);
        }
    }
}

pub fn get_last_error() -> Option<NayrError> {
    match STATE.lock() {
        Ok(g) => g.as_ref().and_then(|s| s.last_error.clone()),
        Err(_) => None,
    }
}

pub fn clear_last_error() {
    if let Ok(mut g) = STATE.lock() {
        if let Some(s) = g.as_mut() {
            s.last_error = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: this test owns the process-wide state; keep it the only test that
    // mutates it.
    #[test]
    fn init_shutdown_cycle() {
        let _ = shutdown();
        assert!(!is_initialized());
        initialize(CoreConfig::default()).unwrap();
        assert!(is_initialized());
        assert_eq!(initialize(CoreConfig::default()).unwrap_err().code, ErrorCode::AlreadyInitialized);
        set_last_error(NayrError::new(ErrorCode::BadMagic, "x"));
        assert_eq!(get_last_error().unwrap().code, ErrorCode::BadMagic);
        clear_last_error();
        assert!(get_last_error().is_none());
        shutdown().unwrap();
        assert!(!is_initialized());
    }

    #[test]
    fn capabilities_are_honest() {
        let c = capabilities();
        assert!(c.static_encode && c.static_decode);
        assert!(c.sequential_transfer, "sequential transfer is delivered");
        assert!(!c.android_app, "Android app is phase E");
        assert_eq!(c.profiles, &["NVGF-STATIC-1"]);
    }
}
