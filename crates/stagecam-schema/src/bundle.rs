use crate::{AssetRef, BackgroundSource, OverlayKind, ScenePreset, SCHEMA_VERSION};
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleManifest {
    pub schema_version: u32,
    pub exported_at: String,
    pub presets: Vec<ScenePreset>,
    pub skipped_large_assets: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ExportOptions {
    pub include_large_videos: bool,
    pub max_asset_bytes: u64,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            include_large_videos: false,
            max_asset_bytes: 50 * 1024 * 1024, // 50 MB default cap when excluding large videos
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImportResult {
    pub presets: Vec<ScenePreset>,
    pub extracted_assets: usize,
    pub skipped_large_assets: Vec<String>,
}

/// Export presets and referenced local assets to a portable `.stagecam.zip` bundle.
pub fn export_presets_bundle(
    presets: &[ScenePreset],
    output_zip: &Path,
    options: ExportOptions,
) -> Result<BundleManifest> {
    if let Some(parent) = output_zip.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(output_zip)
        .with_context(|| format!("failed to create bundle at {}", output_zip.display()))?;
    let mut zip = ZipWriter::new(file);
    let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut cloned_presets = presets.to_vec();
    let mut packed_map: HashMap<PathBuf, String> = HashMap::new();
    let mut skipped_large_assets = Vec::new();

    for preset in &mut cloned_presets {
        match &mut preset.background.source {
            BackgroundSource::Image { asset } => {
                pack_asset_ref(
                    asset,
                    false,
                    options,
                    &mut packed_map,
                    &mut skipped_large_assets,
                    &mut zip,
                    zip_opts,
                )?;
            }
            BackgroundSource::Video {
                asset,
                fallback_image,
                ..
            } => {
                pack_asset_ref(
                    asset,
                    true,
                    options,
                    &mut packed_map,
                    &mut skipped_large_assets,
                    &mut zip,
                    zip_opts,
                )?;
                if let Some(fb) = fallback_image {
                    pack_asset_ref(
                        fb,
                        false,
                        options,
                        &mut packed_map,
                        &mut skipped_large_assets,
                        &mut zip,
                        zip_opts,
                    )?;
                }
            }
            BackgroundSource::SolidColor { .. } => {}
        }

        for overlay in &mut preset.overlays {
            match &mut overlay.kind {
                OverlayKind::LogoBug { asset, .. } => {
                    pack_asset_ref(
                        asset,
                        false,
                        options,
                        &mut packed_map,
                        &mut skipped_large_assets,
                        &mut zip,
                        zip_opts,
                    )?;
                }
                OverlayKind::AnimatedGraphic { asset, .. } => {
                    pack_asset_ref(
                        asset,
                        true,
                        options,
                        &mut packed_map,
                        &mut skipped_large_assets,
                        &mut zip,
                        zip_opts,
                    )?;
                }
                OverlayKind::LowerThird(_) | OverlayKind::LiveWidget(_) => {}
            }
        }
    }

    let manifest = BundleManifest {
        schema_version: SCHEMA_VERSION,
        exported_at: Utc::now().to_rfc3339(),
        presets: cloned_presets,
        skipped_large_assets,
    };

    zip.start_file("manifest.json", zip_opts)?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    zip.write_all(&manifest_bytes)?;
    zip.finish()?;

    Ok(manifest)
}

fn pack_asset_ref(
    asset: &mut AssetRef,
    is_video: bool,
    options: ExportOptions,
    packed_map: &mut HashMap<PathBuf, String>,
    skipped_large_assets: &mut Vec<String>,
    zip: &mut ZipWriter<File>,
    zip_opts: SimpleFileOptions,
) -> Result<()> {
    let AssetRef::Local { path } = asset else {
        return Ok(());
    };

    let src_path = PathBuf::from(path.as_str());
    if !src_path.is_file() {
        return Ok(());
    }

    if let Some(bundle_rel) = packed_map.get(&src_path) {
        *path = format!("bundle://{bundle_rel}");
        return Ok(());
    }

    let metadata = fs::metadata(&src_path)?;
    if is_video && !options.include_large_videos && metadata.len() > options.max_asset_bytes {
        skipped_large_assets.push(path.clone());
        return Ok(());
    }

    let mut bytes = Vec::new();
    File::open(&src_path)?.read_to_end(&mut bytes)?;

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash_hex = format!("{:x}", hasher.finalize());
    let short_hash = &hash_hex[..12];

    let file_name = src_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset.bin");
    let safe_name: String = file_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let rel_path = format!("assets/{short_hash}_{safe_name}");

    zip.start_file(&rel_path, zip_opts)?;
    zip.write_all(&bytes)?;

    packed_map.insert(src_path, rel_path.clone());
    *path = format!("bundle://{rel_path}");
    Ok(())
}

/// Import a portable `.stagecam.zip` bundle, extracting assets into `assets_root` and remapping paths.
pub fn import_presets_bundle(bundle_zip: &Path, assets_root: &Path) -> Result<ImportResult> {
    let file = File::open(bundle_zip)
        .with_context(|| format!("failed to open bundle {}", bundle_zip.display()))?;
    let mut archive = ZipArchive::new(file)?;

    let manifest: BundleManifest = {
        let mut manifest_entry = archive
            .by_name("manifest.json")
            .context("bundle is missing manifest.json")?;
        let mut buf = Vec::new();
        manifest_entry.read_to_end(&mut buf)?;
        serde_json::from_slice(&buf).context("invalid manifest.json in bundle")?
    };

    if manifest.schema_version > SCHEMA_VERSION {
        bail!(
            "bundle schema version {} is newer than supported version {}",
            manifest.schema_version,
            SCHEMA_VERSION
        );
    }

    fs::create_dir_all(assets_root)?;
    let mut extracted_map: HashMap<String, PathBuf> = HashMap::new();

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx)?;
        let entry_name = entry.name().to_string();
        if entry_name == "manifest.json" || entry.is_dir() {
            continue;
        }
        if !entry_name.starts_with("assets/") {
            continue;
        }
        let rel = Path::new(&entry_name);
        // Protect against zip-slip path traversal
        if rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            bail!("unsafe path inside bundle: {entry_name}");
        }
        let filename = rel
            .file_name()
            .and_then(|s| s.to_str())
            .context("invalid asset filename in bundle")?;
        let dest = assets_root.join(filename);
        let mut out = File::create(&dest)?;
        std::io::copy(&mut entry, &mut out)?;
        extracted_map.insert(entry_name, dest);
    }

    let mut presets = manifest.presets;
    for preset in &mut presets {
        match &mut preset.background.source {
            BackgroundSource::Image { asset } => remap_asset(asset, &extracted_map),
            BackgroundSource::Video {
                asset,
                fallback_image,
                ..
            } => {
                remap_asset(asset, &extracted_map);
                if let Some(fb) = fallback_image {
                    remap_asset(fb, &extracted_map);
                }
            }
            BackgroundSource::SolidColor { .. } => {}
        }
        for overlay in &mut preset.overlays {
            match &mut overlay.kind {
                OverlayKind::LogoBug { asset, .. } | OverlayKind::AnimatedGraphic { asset, .. } => {
                    remap_asset(asset, &extracted_map);
                }
                OverlayKind::LowerThird(_) | OverlayKind::LiveWidget(_) => {}
            }
        }
    }

    Ok(ImportResult {
        presets,
        extracted_assets: extracted_map.len(),
        skipped_large_assets: manifest.skipped_large_assets,
    })
}

fn remap_asset(asset: &mut AssetRef, extracted_map: &HashMap<String, PathBuf>) {
    if let AssetRef::Local { path } = asset {
        if let Some(rel) = path.strip_prefix("bundle://") {
            if let Some(dest) = extracted_map.get(rel) {
                *path = dest.to_string_lossy().to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::default_starter_presets;
    use crate::{CornerSnap, LayerAnimation, OverlayLayer, RectNorm, VideoEndBehavior};
    use tempfile::tempdir;

    #[test]
    fn export_and_import_remaps_local_assets_and_respects_video_size_cap() {
        let dir = tempdir().unwrap();
        let logo_path = dir.path().join("brand logo.svg");
        fs::write(&logo_path, b"<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();

        let big_video = dir.path().join("huge.mp4");
        fs::write(&big_video, vec![0u8; 2048]).unwrap();

        let mut presets = default_starter_presets();
        presets[0].background.source = BackgroundSource::Video {
            asset: AssetRef::Local {
                path: big_video.to_string_lossy().to_string(),
            },
            end_behavior: VideoEndBehavior::FreezeLastFrame,
            fallback_image: None,
        };
        presets[0].overlays.push(OverlayLayer {
            id: "logo-1".into(),
            name: "Logo".into(),
            visible: true,
            opacity: 0.8,
            rect: RectNorm {
                x: 0.03,
                y: 0.03,
                width: 0.12,
                height: 0.12,
            },
            anchor: CornerSnap::TopLeft,
            animation: LayerAnimation::None,
            kind: OverlayKind::LogoBug {
                asset: AssetRef::Local {
                    path: logo_path.to_string_lossy().to_string(),
                },
                preserve_aspect: true,
            },
        });

        let zip_path = dir.path().join("export.stagecam.zip");
        let manifest = export_presets_bundle(
            &presets,
            &zip_path,
            ExportOptions {
                include_large_videos: false,
                max_asset_bytes: 1024,
            },
        )
        .unwrap();
        assert_eq!(manifest.skipped_large_assets.len(), 1);

        let import_assets = dir.path().join("imported_assets");
        let imported = import_presets_bundle(&zip_path, &import_assets).unwrap();
        assert_eq!(imported.extracted_assets, 1);
        assert_eq!(imported.presets.len(), presets.len());

        let imported_logo = imported.presets[0]
            .overlays
            .iter()
            .find(|o| o.id == "logo-1")
            .unwrap();
        match &imported_logo.kind {
            OverlayKind::LogoBug {
                asset: AssetRef::Local { path },
                ..
            } => {
                assert!(Path::new(path).starts_with(&import_assets));
                assert!(Path::new(path).is_file());
            }
            _ => panic!("expected remapped local logo bug"),
        }
    }
}
