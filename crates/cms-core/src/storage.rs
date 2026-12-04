//! Storage abstraction (local disk now; S3-compatible later).
use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::{Error, Result};

#[async_trait]
pub trait Storage: Send + Sync {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<()>;
    async fn delete(&self, key: &str) -> Result<()>;
    /// Public URL for a stored key.
    fn url(&self, key: &str) -> String;
}

pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    fn path(&self, key: &str) -> Result<PathBuf> {
        if key.is_empty() || key.starts_with('/') || Path::new(key).components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return Err(Error::BadRequest("invalid storage key".into()));
        }
        Ok(self.root.join(key))
    }
}

#[async_trait]
impl Storage for LocalStorage {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<()> {
        let p = self.path(key)?;
        if let Some(parent) = p.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(p, bytes).await?;
        Ok(())
    }
    async fn delete(&self, key: &str) -> Result<()> {
        match tokio::fs::remove_file(self.path(key)?).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
    fn url(&self, key: &str) -> String {
        format!("/media/{key}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn rejects_traversal() {
        let s = LocalStorage::new(std::env::temp_dir());
        assert!(s.put("../x", b"a").await.is_err());
        assert!(s.put("/abs", b"a").await.is_err());
    }
}
