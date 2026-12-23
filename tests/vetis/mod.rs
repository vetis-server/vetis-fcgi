#[cfg(feature = "runtime-tokio")]
mod tokio {
    use crate::common::CA_CERT;
    #[cfg(target_family = "unix")]
    use crate::common::fpm::FpmInstance;
    use caramelo::{expect, matchers::eq};
    use deboa::{
        cert::{CertificateExt as _, ContentEncoding},
        request,
    };
    use deboa_tokio::cert::DeboaCertificate;
    use http::Version;
    use serde::Deserialize;
    use std::path::Path;
    use tokio::fs::read_to_string;
    use vetis::{VetisServer, VetisTestResult};
    #[allow(unused_imports)]
    use vetis_fcgi::FcgiHookConfig;
    use vetis_tokio::{ServerConfig, Vetis};

    #[allow(unused)]
    #[derive(Deserialize, Clone, Debug)]
    pub struct VetisConfig {
        worker_threads: usize,
        max_blocking_threads: usize,
        server: ServerConfig,
    }

    #[tokio::test]
    #[cfg(target_family = "unix")]
    async fn test_from_file() -> VetisTestResult<()> {
        std::env::var("PHP_FPM_BIN").expect("set PHP_FPM_BIN to php-fpm path");

        let instance = FpmInstance::start();

        let config_path = Path::new("files/public/vetis-fpm.yaml");
        if config_path.exists() {
            let file = read_to_string(&config_path).await.unwrap();
            let config = serde_yaml_ng::from_str::<VetisConfig>(&file).unwrap();

            let config_clone = config.server.clone();
            expect(config_clone.hosts().len()).to_be(eq(1));

            let host = &config_clone.hosts()[0];
            expect(host.hostname()).to_be(eq("localhost"));

            let mut server = Vetis::from_config(config.server);
            server.start().await?;

            let cert = tokio::fs::read(CA_CERT).await?;
            let client = deboa_tokio::Client::builder()
                .certificate(DeboaCertificate::from_slice(&cert, ContentEncoding::DER))
                .build();

            let request = request::get("https://localhost:8443/index.php?name=Carlos")?
                .version(Version::HTTP_2)
                .send_with(&client)
                .await?;

            assert_eq!(request.status(), http::StatusCode::OK);
            assert_eq!(
                request.text().await?,
                "<html>\n    <head>\n        <title>Hello from PHP</title>\n    </head>\n    <body>\n        <p>Hi!Carlos</p>\n    </body>\n<html>"
            );

            server.stop().await?;
        } else {
            eprintln!(
                "Failed to start server: Config file does not exist: {}",
                config_path.display()
            );
        }

        drop(instance);

        Ok(())
    }
}
