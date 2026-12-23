use crate::FcgiHookConfig;
use caramelo::{expect, matchers::eq};
use vetis::{ToCompactString as _, VetisResult};

#[test]
fn test_build_config() -> VetisResult<()> {
    let config = FcgiHookConfig::builder()
        .directory("/tmp")
        .gateway("127.0.0.1:9090")
        .build()?;
    expect(config.directory()).to_be(eq(&"/tmp".to_compact_string()));
    expect(config.gateway()).to_be(eq(&"127.0.0.1:9090".to_compact_string()));
    Ok(())
}

#[test]
#[should_panic = "Config(Hook(\"Directory cannot be empty\"))"]
fn test_build_config_invalid_directory() {
    FcgiHookConfig::builder()
        .directory("")
        .gateway("127.0.0.1:9090")
        .build()
        .unwrap();
}

#[test]
#[should_panic = "Config(Hook(\"Gateway cannot be empty\"))"]
fn test_build_config_invalid_gateway() {
    FcgiHookConfig::builder().gateway("").build().unwrap();
}

#[test]
fn test_mutate_build_config() -> VetisResult<()> {
    let mut config = FcgiHookConfig::builder()
        .directory("/tmp")
        .gateway("127.0.0.1:9090")
        .build()?;

    *config.directory_mut() = "/www".into();
    *config.gateway_mut() = "localhost:9999".into();

    expect(config.directory()).to_be(eq(&"/www".to_compact_string()));
    expect(config.gateway()).to_be(eq(&"localhost:9999".to_compact_string()));
    Ok(())
}
