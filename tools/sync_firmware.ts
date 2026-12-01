#!/usr/bin/env bun
/**
 * Make the firmware's vendored r2d2-audio an exact copy of this repo's library.
 *
 * This repo is the single source. The firmware keeps its own Cargo.toml; the
 * library sources, build.rs, poppy.character, and poppy.cues are copied.
 * `--check` changes nothing and exits 1 when the copy has drifted.
 */
import { copyFileSync, existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const ROOT = resolve(import.meta.dir, "..");
const argv = Bun.argv.slice(2);
const checkOnly = argv.includes("--check");
const vendorFlag = argv.indexOf("--vendor");
const VENDOR = resolve(
  vendorFlag !== -1 && argv[vendorFlag + 1]
    ? argv[vendorFlag + 1]
    : join(ROOT, "../device/firmware/rust/vendor/r2d2-audio"),
);

if (!existsSync(VENDOR) || !statSync(VENDOR).isDirectory()) {
  console.error(`firmware copy not found: ${VENDOR}`);
  process.exit(1);
}

const srcFiles = readdirSync(join(ROOT, "src"))
  .filter((f) => f.endsWith(".rs"))
  .sort();

const pairs: [string, string][] = [
  ...srcFiles.map((f): [string, string] => [join(ROOT, "src", f), join(VENDOR, "src", f)]),
  [join(ROOT, "build.rs"), join(VENDOR, "build.rs")],
  [join(ROOT, "poppy.character"), join(VENDOR, "poppy.character")],
  [join(ROOT, "poppy.cues"), join(VENDOR, "poppy.cues")],
];

const wantedSrc = new Set(srcFiles);
const extra = existsSync(join(VENDOR, "src"))
  ? readdirSync(join(VENDOR, "src"))
      .filter((f) => f.endsWith(".rs") && !wantedSrc.has(f))
      .map((f) => join(VENDOR, "src", f))
  : [];

const changed = pairs.filter(([src, dst]) => {
  if (!existsSync(dst)) return true;
  return !readFileSync(src).equals(readFileSync(dst));
});

for (const [, dst] of changed) {
  console.log((existsSync(dst) ? "differs " : "missing ") + relative(VENDOR, dst));
}
for (const p of extra) {
  console.log("extra   " + relative(VENDOR, p));
}

if (checkOnly) {
  process.exit(changed.length > 0 || extra.length > 0 ? 1 : 0);
}

for (const [src, dst] of pairs) {
  copyFileSync(src, dst);
}
console.log(`synced ${pairs.length} files into ${VENDOR}`);
