# GitHub Auto-Update & Release Setup Guide

StageCam uses **Tauri v2's `tauri-plugin-updater`** with signed GitHub Releases (`latest.json`). Updates are cryptographically verified with a free local Ed25519 keypair (separate from Apple/Windows OS code signing).

## One-Time Setup (~2 Minutes)

### 1. Generate a Free Ed25519 Signing Keypair
```bash
npx tauri signer generate -w ~/.tauri/stagecam.key
```
This outputs:
- **Private key**: `~/.tauri/stagecam.key` (keep secret — **never** commit to Git)
- **Public key**: `~/.tauri/stagecam.key.pub` (safe to commit)

### 2. Configure `src-tauri/tauri.conf.json`
1. Paste the contents of `~/.tauri/stagecam.key.pub` into `plugins.updater.pubkey`.
2. Update `plugins.updater.endpoints` to your GitHub repo slug:
   ```json
   "endpoints": [
     "https://github.com/<YOUR_USER>/<YOUR_REPO>/releases/latest/download/latest.json"
   ]
   ```
   *(Note: Direct unauthenticated downloads from `releases/latest/download/latest.json` require a **public** GitHub repository.)*

### 3. Add Two GitHub Repository Secrets
In **GitHub → Settings → Secrets and variables → Actions**, add:
- `TAURI_SIGNING_PRIVATE_KEY` — full contents of `~/.tauri/stagecam.key`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — the password you entered when generating the key (leave blank if none)

## Publishing a Release

```bash
npm run release -- 0.2.0
git commit -am "chore: release v0.2.0"
git tag v0.2.0
git push origin main --tags
```

GitHub Actions (`.github/workflows/release.yml`) will automatically:
1. Build **macOS Apple Silicon (`.dmg` + `.app.tar.gz` + `.sig`)**, **macOS Intel**, and **Windows x64 (`.msi` + `-setup.exe` + `.sig`)**.
2. Generate and attach the unified `latest.json` updater manifest to a draft GitHub Release.
3. Once you click **Publish release**, all installed StageCam apps will detect the update automatically and offer a live-call-safe update flow!
