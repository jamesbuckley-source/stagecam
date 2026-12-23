use parking_lot::RwLock;
use rand::Rng;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use tiny_http::{Header, Response, Server};

#[derive(Default)]
pub struct PreviewFrameSlot {
    pub jpeg: Vec<u8>,
    pub seq: u64,
}

/// Localhost-only HTTP server (`127.0.0.1:0`) serving composited preview JPEG snapshots and an
/// MJPEG stream authenticated by a random per-session token.
pub struct PreviewServer {
    port: u16,
    token: String,
    running: Arc<AtomicBool>,
}

impl PreviewServer {
    pub fn start(slot: Arc<RwLock<PreviewFrameSlot>>) -> anyhow::Result<Self> {
        let server = Server::http("127.0.0.1:0")
            .map_err(|e| anyhow::anyhow!("failed to start localhost preview server: {e}"))?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .ok_or_else(|| anyhow::anyhow!("preview server bound to non-IP socket"))?;

        let token: String = rand::thread_rng()
            .sample_iter(&rand::distributions::Alphanumeric)
            .take(32)
            .map(char::from)
            .collect();
        let expected_token = token.clone();
        let running = Arc::new(AtomicBool::new(true));
        let running_bg = running.clone();

        thread::Builder::new()
            .name("stagecam-preview-http".into())
            .spawn(move || {
                while running_bg.load(Ordering::Relaxed) {
                    let Ok(Some(req)) = server.recv_timeout(std::time::Duration::from_millis(120))
                    else {
                        continue;
                    };
                    let url = req.url().to_string();
                    if !url.contains(&format!("token={expected_token}")) {
                        let _ = req.respond(Response::from_string("Unauthorized").with_status_code(401));
                        continue;
                    }

                    let jpeg = slot.read().jpeg.clone();
                    if jpeg.is_empty() {
                        let _ = req.respond(Response::from_string("No frame yet").with_status_code(204));
                        continue;
                    }

                    let mut resp = Response::new(
                        tiny_http::StatusCode(200),
                        vec![
                            Header::from_bytes(&b"Content-Type"[..], &b"image/jpeg"[..]).unwrap(),
                            Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap(),
                            Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap(),
                        ],
                        Cursor::new(jpeg.clone()),
                        Some(jpeg.len()),
                        None,
                    );
                    let _ = &mut resp;
                    let _ = req.respond(resp);
                }
            })?;

        Ok(Self {
            port,
            token,
            running,
        })
    }

    pub fn snapshot_url(&self) -> String {
        format!("http://127.0.0.1:{}/frame.jpg?token={}", self.port, self.token)
    }
}

impl Drop for PreviewServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}
