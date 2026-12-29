// Writes latest.json for the Tauri updater and copies the installer to a file name without spaces.
// Usage: node scripts/release/make-latest.mjs <version> <tag> <bundle-dir> <out-dir>
// GitHub turns spaces in asset names into dots, so the installer is renamed before upload.
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [version, tag, bundleDir, outDir] = process.argv.slice(2);
if (!version || !tag || !bundleDir || !outDir) {
  console.error("Usage: make-latest.mjs <version> <tag> <bundle-dir> <out-dir>");
  process.exit(1);
}

const files = readdirSync(bundleDir);
const installer = files.find((f) => f.endsWith("-setup.exe"));
const signature = files.find((f) => f.endsWith("-setup.exe.sig"));
if (!installer || !signature) {
  console.error(`Expected an NSIS installer and its .sig in ${bundleDir}; found: ${files.join(", ")}`);
  process.exit(1);
}

mkdirSync(outDir, { recursive: true });
const assetName = `coaching-workspace-${version}-x64-setup.exe`;
copyFileSync(join(bundleDir, installer), join(outDir, assetName));

const latest = {
  version,
  notes: `Version ${version}. See the release page for changes.`,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(join(bundleDir, signature), "utf8").trim(),
      url: `https://github.com/jacobmarch/coaching-tool/releases/download/${tag}/${assetName}`,
    },
  },
};
writeFileSync(join(outDir, "latest.json"), JSON.stringify(latest, null, 2) + "\n");
console.log(`Wrote latest.json and ${assetName}.`);
