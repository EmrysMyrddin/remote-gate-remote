use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DurationSeconds};
use std::time::Duration;

use lazy_static::lazy_static;

lazy_static! {
    pub static ref config: Config =
        serde_json::from_str(include_str!("../config.json")).expect("config is invalid");
    pub static ref WS_URI: String = config.api.base_url.clone() + "/gate/";
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct Config {
    pub wifi: WifiConfig,
    pub api: ApiConfig,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct WifiConfig {
    pub networks: Vec<embedded_svc::wifi::ClientConfiguration>,
}

#[serde_as]
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct ApiConfig {
    pub base_url: String,
    pub api_key: String,

    #[serde(default = "default_timeout")]
    #[serde_as(as = "Option<DurationSeconds<u64>>")]
    pub timeout: Option<Duration>,
}

fn default_timeout() -> Option<Duration> {
    Some(Duration::from_secs(60))
}
