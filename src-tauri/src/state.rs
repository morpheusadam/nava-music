//! Shared application state.
use std::sync::Arc;

use parking_lot::RwLock;

use crate::auth::Auth;
use crate::cache::Cache;
use crate::downloads::Downloads;
use crate::innertube::InnerTube;
use crate::library::Library;
use crate::net::Net;
use crate::settings::Settings;

pub struct AppState {
    pub settings: Arc<RwLock<Settings>>,
    pub net: Arc<Net>,
    pub auth: Arc<Auth>,
    pub yt: InnerTube,
    pub cache: Arc<Cache>,
    pub downloads: Arc<Downloads>,
    pub library: Arc<Library>,
    pub port: u16,
    pub token: String,
}

impl AppState {
    pub fn loopback_base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}
