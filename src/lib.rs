#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
use crate::tokio::FcgiHook;
use serde::{Deserialize, Serialize};
use vetis::{
    Str, ToCompactString, VetisHook, VetisResult,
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
    index: Str,
    split: Str,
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

    /// Allow set index file name.
    pub fn index(mut self, index: &str) -> Self {
        self.index = index.into();
        self
    }

    /// Allow set split substring.
    pub fn split(mut self, split: &str) -> Self {
        self.split = split.into();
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
        if self.split.is_empty() {
            return Err(VetisError::config(ConfigError::hook(
                "Split substring cannot be empty",
            )));
        }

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
            index: self.index,
            split: self.split,
            gateway: self.gateway,
            directory: self.directory,
        })
    }
}

fn default_index() -> Str {
    "index.php".to_compact_string()
}

fn default_split() -> Str {
    ".php".to_compact_string()
}

/// Configuration for a dns hook.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FcgiHookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    #[serde(default = "default_index")]
    index: Str,
    #[serde(default = "default_split")]
    split: Str,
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
            index: "index.php".into(),
            split: ".php".into(),
            gateway: "127.0.0.1:9000".into(),
            directory: "/www/sites/default".into(),
        }
    }

    /// Returns index filename.
    pub fn index(&self) -> &Str {
        &self.index
    }

    /// Returns a mutable reference of index filename.
    pub fn index_mut(&mut self) -> &mut Str {
        &mut self.index
    }

    /// Returns split.
    pub fn split(&self) -> &Str {
        &self.split
    }

    /// Returns a mutable reference of split.
    pub fn split_mut(&mut self) -> &mut Str {
        &mut self.split
    }

    /// Returns gateway for php scripts.
    pub fn gateway(&self) -> &Str {
        &self.gateway
    }

    /// Returns a mutable reference of gateway for php scripts.
    pub fn gateway_mut(&mut self) -> &mut Str {
        &mut self.gateway
    }

    /// Returns directory for php scripts.
    pub fn directory(&self) -> &Str {
        &self.directory
    }

    /// Returns a mutable reference of directory for php scripts.
    pub fn directory_mut(&mut self) -> &mut Str {
        &mut self.directory
    }
}
