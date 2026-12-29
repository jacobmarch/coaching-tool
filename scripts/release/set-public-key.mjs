// Puts the updater public key into src-tauri/tauri.conf.json.
// Usage: node scripts/release/set-public-key.mjs <path-to-.key.pub>
import { readFileSync, writeFileSync } from "node:fs";

const placeholder = "REPLACE_WITH_UPDATER_PUBLIC_KEY";
const keyFile = process.argv[2];
if (!keyFile) {
  console.error("Usage: node scripts/release/set-public-key.mjs <path-to-.key.pub>");
  process.exit(1);
}
const publicKey = readFileSync(keyFile, "utf8").trim();
if (!publicKey || publicKey.includes("\n") || publicKey.includes(placeholder)) {
  console.error("The public key file must hold one non-empty line that is not the placeholder.");
  process.exit(1);
}

const confPath = "src-tauri/tauri.conf.json";
const conf = JSON.parse(readFileSync(confPath, "utf8"));
conf.plugins.updater.pubkey = publicKey;
writeFileSync(confPath, JSON.stringify(conf, null, 2) + "\n");
console.log("Updater public key written to src-tauri/tauri.conf.json.");
