#!/usr/bin/env node
/**
 * Atomically bumps StageCam version across package.json, Cargo.toml, and src-tauri/tauri.conf.json.
 * Usage: npm run release -- 0.2.0
 */
import fs from "node:fs";
import path from "node:path";

const nextVersion = process.argv[2];
if (!nextVersion || !/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(nextVersion)) {
  console.error("Usage: npm run release -- <semver>   (e.g. npm run release -- 0.2.0)");
  process.exit(1);
}

const root = process.cwd();

const pkgPath = path.join(root, "package.json");
const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
pkg.version = nextVersion;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");

const tauriConfPath = path.join(root, "src-tauri", "tauri.conf.json");
const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
tauriConf.version = nextVersion;
fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConf, null, 2) + "\n");

const cargoPath = path.join(root, "Cargo.toml");
const cargoText = fs.readFileSync(cargoPath, "utf8");
const updatedCargo = cargoText.replace(
  /(\[workspace\.package\][\s\S]*?version\s*=\s*")([^"]+)(")/,
  `$1${nextVersion}$3`,
);
fs.writeFileSync(cargoPath, updatedCargo);

console.log(`Updated version to ${nextVersion} in package.json, Cargo.toml, and src-tauri/tauri.conf.json.`);
console.log(`\nNext steps to publish a GitHub auto-update release:`);
console.log(`  git commit -am "chore: release v${nextVersion}"`);
console.log(`  git tag v${nextVersion}`);
console.log(`  git push origin main --tags`);
