use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use stagecam_schema::{FitMode, VideoEndBehavior};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegStatus {
    pub available: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoPlayerState {
    Playing,
    FrozenOnLastFrame,
    FadingToFallback,
    HoldingFallback,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub state: VideoPlayerState,
}

/// Checks whether an FFmpeg executable is already installed on PATH or in the ffmpeg-sidecar location.
pub fn find_ffmpeg_binary() -> Option<PathBuf> {
    let sidecar = ffmpeg_sidecar::paths::ffmpeg_path();
    if sidecar.is_file() {
        return Some(sidecar);
    }
    if Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from("ffmpeg"));
    }
    None
}

/// Ensures an FFmpeg binary is available, auto-downloading a standalone build if missing.
pub fn ensure_ffmpeg_available() -> Result<PathBuf> {
    if let Some(path) = find_ffmpeg_binary() {
        return Ok(path);
    }
    ffmpeg_sidecar::download::auto_download()
        .context("failed to auto-download standalone FFmpeg binary")?;
    find_ffmpeg_binary().context("FFmpeg still not found after auto-download")
}

/// Streaming FFmpeg video decoder with O(1) memory footprint for very long local or remote videos
/// and full support for Loop, FreezeLastFrame, and FadeToFallback end behaviors.
pub struct VideoPlayer {
    source_uri: String,
    width: u32,
    height: u32,
    fps: u32,
    fit: FitMode,
    end_behavior: VideoEndBehavior,
    fallback_rgba: Option<Vec<u8>>,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    last_frame: Vec<u8>,
    scratch_frame: Vec<u8>,
    has_decoded_any: bool,
    state: VideoPlayerState,
    fade_step: u32,
    fade_total_steps: u32,
    preserve_alpha: bool,
}

impl VideoPlayer {
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        source_uri: impl Into<String>,
        width: u32,
        height: u32,
        fps: u32,
        fit: FitMode,
        end_behavior: VideoEndBehavior,
        fallback_rgba: Option<Vec<u8>>,
        preserve_alpha: bool,
    ) -> Result<Self> {
        let source_uri = source_uri.into();
        let fps = fps.max(1);
        let frame_bytes = (width as usize) * (height as usize) * 4;
        if let Some(ref fb) = fallback_rgba {
            if fb.len() != frame_bytes {
                bail!(
                    "fallback RGBA buffer size {} does not match {}x{} ({})",
                    fb.len(),
                    width,
                    height,
                    frame_bytes
                );
            }
        }

        let fade_total_steps = match end_behavior {
            VideoEndBehavior::FadeToFallback { duration_ms } => {
                ((duration_ms as f32 / 1000.0) * fps as f32).round().max(1.0) as u32
            }
            _ => 0,
        };

        let mut player = Self {
            source_uri,
            width,
            height,
            fps,
            fit,
            end_behavior,
            fallback_rgba,
            child: None,
            stdout: None,
            last_frame: vec![0u8; frame_bytes],
            scratch_frame: vec![0u8; frame_bytes],
            has_decoded_any: false,
            state: VideoPlayerState::Playing,
            fade_step: 0,
            fade_total_steps,
            preserve_alpha,
        };
        player.spawn_ffmpeg()?;
        Ok(player)
    }

    fn spawn_ffmpeg(&mut self) -> Result<()> {
        let ffmpeg_bin = find_ffmpeg_binary()
            .context("FFmpeg binary is not installed; run first-launch setup or install ffmpeg")?;

        let mut cmd = Command::new(ffmpeg_bin);
        cmd.arg("-hide_banner")
            .arg("-loglevel")
            .arg("error");

        // Hardware acceleration is great for opaque background videos; for alpha-channel WebM/VP9
        // software libvpx-vp9 preserves the alpha plane reliably across platforms.
        if !self.preserve_alpha {
            cmd.arg("-hwaccel").arg("auto");
        } else if self.source_uri.to_ascii_lowercase().ends_with(".webm") {
            cmd.arg("-c:v").arg("libvpx-vp9");
        }

        if matches!(self.end_behavior, VideoEndBehavior::Loop) {
            cmd.arg("-stream_loop").arg("-1");
        }

        let vf = match self.fit {
            FitMode::Cover => format!(
                "scale={}:{}:force_original_aspect_ratio=increase,crop={}:{}",
                self.width, self.height, self.width, self.height
            ),
            FitMode::Contain => format!(
                "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:color=0x00000000",
                self.width, self.height, self.width, self.height
            ),
            FitMode::Stretch => format!("scale={}:{}", self.width, self.height),
        };

        cmd.arg("-i")
            .arg(&self.source_uri)
            .arg("-an")
            .arg("-sn")
            .arg("-dn")
            .arg("-vf")
            .arg(vf)
            .arg("-r")
            .arg(self.fps.to_string())
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("rgba")
            .arg("pipe:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn ffmpeg for {}", self.source_uri))?;
        let stdout = child
            .stdout
            .take()
            .context("failed to capture ffmpeg stdout")?;

        self.child = Some(child);
        self.stdout = Some(stdout);
        self.state = VideoPlayerState::Playing;
        self.fade_step = 0;
        Ok(())
    }

    pub fn state(&self) -> VideoPlayerState {
        self.state
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Restarts playback from the beginning of the video.
    pub fn restart(&mut self) -> Result<()> {
        self.kill_child();
        self.has_decoded_any = false;
        self.fade_step = 0;
        self.spawn_ffmpeg()
    }

    /// Advances the video stream by one frame and returns the current RGBA buffer and playback state.
    pub fn next_frame(&mut self) -> Result<VideoFrame> {
        match self.state {
            VideoPlayerState::Playing => {
                let mut read_ok = false;
                if let Some(ref mut stdout) = self.stdout {
                    if read_exact_or_eof(stdout, &mut self.scratch_frame)? {
                        std::mem::swap(&mut self.last_frame, &mut self.scratch_frame);
                        self.has_decoded_any = true;
                        read_ok = true;
                    }
                }

                if read_ok {
                    return Ok(VideoFrame {
                        width: self.width,
                        height: self.height,
                        rgba: self.last_frame.clone(),
                        state: VideoPlayerState::Playing,
                    });
                }

                // Reached EOF on the FFmpeg stream.
                self.kill_child();
                match self.end_behavior {
                    VideoEndBehavior::Loop => {
                        // Fallback re-spawn if FFmpeg exited unexpectedly during a remote loop
                        self.spawn_ffmpeg()?;
                        Ok(VideoFrame {
                            width: self.width,
                            height: self.height,
                            rgba: self.last_frame.clone(),
                            state: VideoPlayerState::Playing,
                        })
                    }
                    VideoEndBehavior::FreezeLastFrame => {
                        self.state = VideoPlayerState::FrozenOnLastFrame;
                        Ok(VideoFrame {
                            width: self.width,
                            height: self.height,
                            rgba: self.last_frame.clone(),
                            state: self.state,
                        })
                    }
                    VideoEndBehavior::FadeToFallback { .. } => {
                        if self.fallback_rgba.is_some() {
                            self.state = VideoPlayerState::FadingToFallback;
                            self.step_fade()
                        } else {
                            self.state = VideoPlayerState::FrozenOnLastFrame;
                            Ok(VideoFrame {
                                width: self.width,
                                height: self.height,
                                rgba: self.last_frame.clone(),
                                state: self.state,
                            })
                        }
                    }
                }
            }
            VideoPlayerState::FrozenOnLastFrame => Ok(VideoFrame {
                width: self.width,
                height: self.height,
                rgba: self.last_frame.clone(),
                state: VideoPlayerState::FrozenOnLastFrame,
            }),
            VideoPlayerState::FadingToFallback => self.step_fade(),
            VideoPlayerState::HoldingFallback => {
                let rgba = self
                    .fallback_rgba
                    .clone()
                    .unwrap_or_else(|| self.last_frame.clone());
                Ok(VideoFrame {
                    width: self.width,
                    height: self.height,
                    rgba,
                    state: VideoPlayerState::HoldingFallback,
                })
            }
            VideoPlayerState::Stopped => Ok(VideoFrame {
                width: self.width,
                height: self.height,
                rgba: self.last_frame.clone(),
                state: VideoPlayerState::Stopped,
            }),
        }
    }

    fn step_fade(&mut self) -> Result<VideoFrame> {
        let Some(ref fallback) = self.fallback_rgba else {
            self.state = VideoPlayerState::FrozenOnLastFrame;
            return Ok(VideoFrame {
                width: self.width,
                height: self.height,
                rgba: self.last_frame.clone(),
                state: self.state,
            });
        };

        self.fade_step = self.fade_step.saturating_add(1);
        let t = (self.fade_step as f32 / self.fade_total_steps.max(1) as f32).clamp(0.0, 1.0);

        if t >= 1.0 {
            self.state = VideoPlayerState::HoldingFallback;
            return Ok(VideoFrame {
                width: self.width,
                height: self.height,
                rgba: fallback.clone(),
                state: VideoPlayerState::HoldingFallback,
            });
        }

        let inv_t = 1.0 - t;
        let mut blended = vec![0u8; self.last_frame.len()];
        for i in 0..blended.len() {
            let v = self.last_frame[i] as f32 * inv_t + fallback[i] as f32 * t;
            blended[i] = v.round().clamp(0.0, 255.0) as u8;
        }

        Ok(VideoFrame {
            width: self.width,
            height: self.height,
            rgba: blended,
            state: VideoPlayerState::FadingToFallback,
        })
    }

    fn kill_child(&mut self) {
        self.stdout = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.kill_child();
    }
}

/// Reads an exact frame buffer, returning `Ok(false)` cleanly on EOF.
fn read_exact_or_eof(reader: &mut impl Read, buf: &mut [u8]) -> Result<bool> {
    let mut offset = 0;
    while offset < buf.len() {
        let n = reader.read(&mut buf[offset..])?;
        if n == 0 {
            return Ok(false);
        }
        offset += n;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn generate_solid_mp4(path: &std::path::Path, color: &str, duration_sec: &str, fps: u32) {
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                &format!("color=c={color}:s=64x36:r={fps}:d={duration_sec}"),
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                path.to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("ffmpeg must be available for media tests");
        assert!(status.success(), "ffmpeg failed to generate test clip");
    }

    #[test]
    fn video_end_behavior_loop_continues_past_clip_duration() {
        if find_ffmpeg_binary().is_none() {
            return;
        }
        let dir = tempdir().unwrap();
        let clip = dir.path().join("short.mp4");
        generate_solid_mp4(&clip, "red", "0.5", 10);

        let mut player = VideoPlayer::open(
            clip.to_string_lossy(),
            64,
            36,
            10,
            FitMode::Cover,
            VideoEndBehavior::Loop,
            None,
            false,
        )
        .unwrap();

        // Clip is 5 frames; reading 12 frames proves seamless looping.
        for _ in 0..12 {
            let frame = player.next_frame().unwrap();
            assert_eq!(frame.state, VideoPlayerState::Playing);
            assert!(frame.rgba[0] > 180, "expected red pixel, got {:?}", &frame.rgba[0..4]);
        }
    }

    #[test]
    fn video_end_behavior_freeze_holds_last_frame_on_eof() {
        if find_ffmpeg_binary().is_none() {
            return;
        }
        let dir = tempdir().unwrap();
        let clip = dir.path().join("freeze.mp4");
        generate_solid_mp4(&clip, "blue", "0.3", 10);

        let mut player = VideoPlayer::open(
            clip.to_string_lossy(),
            64,
            36,
            10,
            FitMode::Cover,
            VideoEndBehavior::FreezeLastFrame,
            None,
            false,
        )
        .unwrap();

        let mut saw_frozen = false;
        for _ in 0..10 {
            let frame = player.next_frame().unwrap();
            if frame.state == VideoPlayerState::FrozenOnLastFrame {
                saw_frozen = true;
                assert!(frame.rgba[2] > 180, "frozen frame should preserve blue channel");
            }
        }
        assert!(saw_frozen, "expected player to transition to FrozenOnLastFrame");
    }

    #[test]
    fn video_end_behavior_fade_to_fallback_transitions_smoothly() {
        if find_ffmpeg_binary().is_none() {
            return;
        }
        let dir = tempdir().unwrap();
        let clip = dir.path().join("fade.mp4");
        generate_solid_mp4(&clip, "red", "0.3", 10);

        // Pure green fallback image (64x36 RGBA)
        let mut fallback = vec![0u8; 64 * 36 * 4];
        for px in fallback.chunks_exact_mut(4) {
            px.copy_from_slice(&[0, 255, 0, 255]);
        }

        let mut player = VideoPlayer::open(
            clip.to_string_lossy(),
            64,
            36,
            10,
            FitMode::Cover,
            VideoEndBehavior::FadeToFallback { duration_ms: 400 },
            Some(fallback),
            false,
        )
        .unwrap();

        let mut saw_fading = false;
        let mut saw_holding = false;
        for _ in 0..15 {
            let frame = player.next_frame().unwrap();
            match frame.state {
                VideoPlayerState::FadingToFallback => {
                    saw_fading = true;
                    assert!(frame.rgba[0] > 0 && frame.rgba[1] > 0);
                }
                VideoPlayerState::HoldingFallback => {
                    saw_holding = true;
                    assert_eq!(&frame.rgba[0..4], &[0, 255, 0, 255]);
                }
                _ => {}
            }
        }
        assert!(saw_fading, "expected intermediate FadingToFallback frames");
        assert!(saw_holding, "expected final HoldingFallback state");
    }
}
