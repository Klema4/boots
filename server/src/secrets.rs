//! Vault abstraction — MVP reads provider keys from env only.

use crate::config::Config;

pub struct Secrets;

impl Secrets {
    pub fn openrouter_key(config: &Config) -> Option<String> {
        config.openrouter_api_key.clone()
    }
}