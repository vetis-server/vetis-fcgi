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
    target: Str,
}

impl HookConfigBuilder {
    /// Allow set a matcher
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn matcher<M>(mut self, matcher: M) -> Self
    where
        M: MatcherConfig + Send + Sync + 'static,
    {
        self.matcher = Some(Box::new(matcher));
        self
    }

    /// Allow set the target of the proxy path.
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn target(mut self, target: &str) -> Self {
        self.target = target.into();
        self
    }

    /// Build the `FcgiHookConfig` with the configured settings.
    ///
    /// # Returns
    ///
    /// * `VetisResult<FcgiHookConfig>` - The `FcgiHookConfig` with the configured settings.
    pub fn build(self) -> VetisResult<FcgiHookConfig> {
        if self
            .target
            .is_empty()
        {
            return Err(VetisError::config(ConfigError::hook("Target cannot be empty")));
        }

        Ok(FcgiHookConfig { matcher: self.matcher, target: self.target })
    }
}

/// Configuration for a dns hook.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FcgiHookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    target: Str,
}

#[typetag::serde(name = "dns")]
impl vetis::hook::HookConfig for FcgiHookConfig {
    fn matcher(&self) -> Option<&dyn MatcherConfig> {
        self.matcher
            .as_deref()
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
    ///
    /// # Returns
    ///
    /// * `FcgiHookConfigBuilder` - The builder.
    pub fn builder() -> HookConfigBuilder {
        HookConfigBuilder { matcher: None, target: "http://localhost:8080".into() }
    }

    /// Returns the target of the proxy path.
    ///
    /// # Returns
    ///
    /// * `&str` - The target of the proxy path.
    pub fn target(&self) -> &str {
        &self.target
    }
}
