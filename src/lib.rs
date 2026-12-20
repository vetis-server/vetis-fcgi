#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
use crate::tokio::FcgiHook;
use serde::{Deserialize, Serialize};
use vetis::{
    Str, VetisHook, VetisResult,
    errors::{ConfigError, VetisError},
    matcher::MatcherConfig,
};

#[cfg(feature = "runtime-tokio")]
/// Tokio runtime support module
pub mod tokio;

#[cfg(test)]
mod tests;

/// Builder for creating `HookConfigBuilder` instances.
pub struct HookConfigBuilder {
    matcher: Option<Box<dyn MatcherConfig>>,
    gateway: Str,
    directory: Str,
}

impl HookConfigBuilder {
    /// Allow set a matcher
    pub fn matcher<M>(mut self, matcher: M) -> Self
    where
        M: MatcherConfig + Send + Sync + 'static,
    {
        self.matcher = Some(Box::new(matcher));
        self
    }

    /// Allow set php-fpm address.
    pub fn gateway(mut self, gateway: &str) -> Self {
        self.gateway = gateway.into();
        self
    }

    /// Allow set directory for php scripts.
    pub fn directory(mut self, directory: &str) -> Self {
        self.directory = directory.into();
        self
    }

    /// Build the `FcgiHookConfig` with the configured settings.
    pub fn build(self) -> VetisResult<FcgiHookConfig> {
        if self.gateway.is_empty() {
            return Err(VetisError::config(ConfigError::hook(
                "Gateway cannot be empty",
            )));
        }

        if self.directory.is_empty() {
            return Err(VetisError::config(ConfigError::hook(
                "Directory cannot be empty",
            )));
        }

        Ok(FcgiHookConfig {
            matcher: self.matcher,
            gateway: self.gateway,
            directory: self.directory,
        })
    }
}

/// Configuration for a dns hook.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FcgiHookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    gateway: Str,
    directory: Str,
}

#[typetag::serde(name = "fcgi")]
impl vetis::hook::HookConfig for FcgiHookConfig {
    fn matcher(&self) -> Option<&dyn MatcherConfig> {
        self.matcher.as_deref()
    }

    fn boxed_clone(&self) -> Box<dyn vetis::hook::HookConfig> {
        Box::new(self.clone())
    }

    fn boxed_hook(&self) -> Box<dyn VetisHook> {
        Box::new(FcgiHook::new(self.clone()))
    }
}

impl FcgiHookConfig {
    /// Creates a new `FcgiHookConfigBuilder` with default settings.
    pub fn builder() -> HookConfigBuilder {
        HookConfigBuilder {
            matcher: None,
            gateway: "127.0.0.1:9000".into(),
            directory: "/www/sites/default".into(),
        }
    }

    /// Returns gateway for php scripts.
    pub fn gateway(&self) -> &str {
        &self.gateway
    }

    /// Returns a mutable reference of gateway for php scripts.
    pub fn gateway_mut(&mut self) -> &mut str {
        &mut self.gateway
    }

    /// Returns directory for php scripts.
    pub fn directory(&self) -> &str {
        &self.directory
    }

    /// Returns a mutable reference of directory for php scripts.
    pub fn directory_mut(&mut self) -> &mut str {
        &mut self.directory
    }
}
