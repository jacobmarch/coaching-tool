// Sets the app version in Cargo.toml and tauri.conf.json before a release build.
// Usage: node scripts/release/set-version.mjs 0.2.0
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) {
  console.error(`Expected a plain x.y.z version, got "${version}".`);
  process.exit(1);
}

const cargoPath = "src-tauri/Cargo.toml";
const cargo = readFileSync(cargoPath, "utf8");
const cargoNext = cargo.replace(/^version = "[^"]*"/m, `version = "${version}"`);
if (cargoNext === cargo && !cargo.includes(`version = "${version}"`)) {
  console.error("Could not find the package version in Cargo.toml.");
  process.exit(1);
}
writeFileSync(cargoPath, cargoNext);

const confPath = "src-tauri/tauri.conf.json";
const conf = JSON.parse(readFileSync(confPath, "utf8"));
conf.version = version;
writeFileSync(confPath, JSON.stringify(conf, null, 2) + "\n");
console.log(`Version set to ${version}.`);
