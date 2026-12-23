use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use stagecam_schema::AssetRef;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum ResolvedAsset {
    LocalFile(PathBuf),
    RemoteStream(String),
}

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub url: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// Manages local caching of remote images/logos (auto-cached) and remote videos (streamed by default,
/// with optional offline caching).
#[derive(Debug, Clone)]
pub struct AssetCache {
    root_dir: PathBuf,
    client: reqwest::Client,
}

impl AssetCache {
    pub fn new(root_dir: impl Into<PathBuf>) -> Result<Self> {
        let root_dir = root_dir.into();
        fs::create_dir_all(&root_dir)?;
        let client = reqwest::Client::builder()
            .user_agent("StageCam/0.1")
            .build()?;
        Ok(Self { root_dir, client })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Computes a deterministic local cache path for a remote URL.
    pub fn cache_path_for_url(&self, url: &str) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let hex = format!("{:x}", hasher.finalize());

        let ext = url
            .split('?')
            .next()
            .and_then(|base| base.rsplit('/').next())
            .and_then(|file| file.rsplit_once('.'))
            .map(|(_, e)| e)
            .filter(|e| !e.is_empty() && e.len() <= 6 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or("bin");

        self.root_dir.join(format!("{}_{}.{}", &hex[..16], &hex[16..24], ext))
    }

    pub fn is_cached(&self, url: &str) -> bool {
        self.cache_path_for_url(url).is_file()
    }

    /// Resolves an `AssetRef` without performing network I/O.
    /// - Local paths resolve directly.
    /// - Remote URLs return the local cached file if already cached, otherwise `RemoteStream`.
    pub fn resolve_sync(&self, asset: &AssetRef) -> ResolvedAsset {
        match asset {
            AssetRef::Local { path } => ResolvedAsset::LocalFile(PathBuf::from(path)),
            AssetRef::Remote { url, .. } => {
                let cached = self.cache_path_for_url(url);
                if cached.is_file() {
                    ResolvedAsset::LocalFile(cached)
                } else {
                    ResolvedAsset::RemoteStream(url.clone())
                }
            }
        }
    }

    /// Downloads a remote URL atomically into the cache directory and returns the cached path.
    pub async fn fetch_to_cache<F>(&self, url: &str, mut on_progress: F) -> Result<PathBuf>
    where
        F: FnMut(DownloadProgress),
    {
        let dest = self.cache_path_for_url(url);
        if dest.is_file() {
            return Ok(dest);
        }

        let mut resp = self
            .client
            .get(url)
            .send()
            .await
            .with_context(|| format!("failed to fetch remote asset {url}"))?
            .error_for_status()?;

        let total_bytes = resp.content_length();
        let tmp = dest.with_extension("part");
        let mut file = fs::File::create(&tmp)?;
        let mut downloaded_bytes = 0u64;

        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk)?;
            downloaded_bytes += chunk.len() as u64;
            on_progress(DownloadProgress {
                url: url.to_string(),
                downloaded_bytes,
                total_bytes,
            });
        }
        file.flush()?;
        drop(file);

        fs::rename(&tmp, &dest)?;
        Ok(dest)
    }

    /// Resolves an image or logo asset, auto-caching remote URLs locally.
    pub async fn resolve_image_asset(&self, asset: &AssetRef) -> Result<PathBuf> {
        match asset {
            AssetRef::Local { path } => Ok(PathBuf::from(path)),
            AssetRef::Remote { url, .. } => self.fetch_to_cache(url, |_| {}).await,
        }
    }

    /// Resolves a video asset: streams remote URLs directly unless `cache_offline` is true
    /// (or it is already present in the cache).
    pub async fn resolve_video_asset<F>(
        &self,
        asset: &AssetRef,
        on_progress: F,
    ) -> Result<ResolvedAsset>
    where
        F: FnMut(DownloadProgress),
    {
        match asset {
            AssetRef::Local { path } => Ok(ResolvedAsset::LocalFile(PathBuf::from(path))),
            AssetRef::Remote { url, cache_offline } => {
                if *cache_offline {
                    let cached = self.fetch_to_cache(url, on_progress).await?;
                    Ok(ResolvedAsset::LocalFile(cached))
                } else {
                    Ok(self.resolve_sync(asset))
                }
            }
        }
    }

    /// Removes a cached remote asset from disk, if present.
    pub fn evict(&self, url: &str) -> Result<bool> {
        let path = self.cache_path_for_url(url);
        if path.is_file() {
            fs::remove_file(path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn cache_path_is_deterministic_and_preserves_extension() {
        let dir = tempdir().unwrap();
        let cache = AssetCache::new(dir.path()).unwrap();
        let p1 = cache.cache_path_for_url("https://example.com/media/bg.mp4?token=abc");
        let p2 = cache.cache_path_for_url("https://example.com/media/bg.mp4?token=abc");
        assert_eq!(p1, p2);
        assert_eq!(p1.extension().and_then(|e| e.to_str()), Some("mp4"));

        let asset = AssetRef::Remote {
            url: "https://example.com/media/bg.mp4?token=abc".into(),
            cache_offline: false,
        };
        assert!(matches!(
            cache.resolve_sync(&asset),
            ResolvedAsset::RemoteStream(_)
        ));

        fs::write(&p1, b"fake mp4").unwrap();
        assert!(cache.is_cached("https://example.com/media/bg.mp4?token=abc"));
        assert!(matches!(
            cache.resolve_sync(&asset),
            ResolvedAsset::LocalFile(p) if p == p1
        ));
        assert!(cache.evict("https://example.com/media/bg.mp4?token=abc").unwrap());
        assert!(!cache.is_cached("https://example.com/media/bg.mp4?token=abc"));
    }
}
