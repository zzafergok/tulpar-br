use std::fmt;
use std::time::Duration;

use aws_sdk_s3::Client;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::presigning::PresigningConfig;
use secrecy::ExposeSecret as _;
use tulpar_application::error::PortError;
use tulpar_application::ports::storage::{ObjectStorage, PresignedPut};
use tulpar_shared::config::S3Settings;

#[derive(Clone)]
pub struct S3ObjectStorage {
    client: Client,
    bucket: String,
    public_base_url: String,
}

impl fmt::Debug for S3ObjectStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3ObjectStorage")
            .field("bucket", &self.bucket)
            .finish_non_exhaustive()
    }
}

impl S3ObjectStorage {
    #[must_use]
    pub fn new(settings: &S3Settings) -> Self {
        let creds = Credentials::new(
            settings.access_key.expose_secret(),
            settings.secret_key.expose_secret(),
            None,
            None,
            "tulpar-s3",
        );
        let conf = aws_sdk_s3::Config::builder()
            .region(Region::new(settings.region.clone()))
            .endpoint_url(&settings.endpoint)
            .force_path_style(true)
            .credentials_provider(creds)
            .build();

        Self {
            client: Client::from_conf(conf),
            bucket: settings.bucket.clone(),
            public_base_url: settings.public_base_url.trim_end_matches('/').to_owned(),
        }
    }
}

#[async_trait::async_trait]
impl ObjectStorage for S3ObjectStorage {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        expires_in_secs: u64,
    ) -> Result<PresignedPut, PortError> {
        let presigning = PresigningConfig::expires_in(Duration::from_secs(expires_in_secs))
            .map_err(|e| PortError::Storage(e.to_string()))?;

        let req = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .presigned(presigning)
            .await
            .map_err(|e| PortError::Storage(e.to_string()))?;

        Ok(PresignedPut {
            upload_url: req.uri().to_owned(),
            public_url: format!("{}/{}", self.public_base_url, key),
            expires_in_secs,
        })
    }

    async fn presign_get(&self, key: &str, expires_in_secs: u64) -> Result<String, PortError> {
        let presigning = PresigningConfig::expires_in(Duration::from_secs(expires_in_secs))
            .map_err(|e| PortError::Storage(e.to_string()))?;

        let req = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .presigned(presigning)
            .await
            .map_err(|e| PortError::Storage(e.to_string()))?;

        Ok(req.uri().to_owned())
    }
}
