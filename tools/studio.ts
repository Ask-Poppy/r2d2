#!/usr/bin/env bun
/** Local Poppy Sound Studio. Runs the real Rust renderer; zero external packages. */
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dir, "..");
const BINARY = join(ROOT, "target/release/r2d2");
const CHARACTER = join(ROOT, "poppy.character");
const CUES_FILE = join(ROOT, "poppy.cues");

const EVENTS = [
  "wake", "touched", "shaken", "head-shake", "charging", "listening",
  "thinking", "reply", "error", "success", "alert", "idle", "sleep",
] as const;

const ACTS = new Set([
  "hello", "acknowledge", "listening", "working", "curious",
  "got-it", "oops", "alert", "goodbye", "head-shake", "charge",
]);

function parsePort(argv: string[]): number {
  const idx = argv.indexOf("--port");
  if (idx !== -1 && argv[idx + 1]) {
    const p = Number(argv[idx + 1]);
    if (Number.isInteger(p) && p > 0 && p <= 65535) return p;
  }
  return 8765;
}

async function runR2d2(args: string[]): Promise<string> {
  const proc = Bun.spawn([BINARY, ...args], {
    stdout: "pipe",
    stderr: "pipe",
  });
  const [stdout, stderr, code] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ]);
  if (code !== 0) {
    const msg = stderr
      .trim()
      .replace(/^Error:\s*/, "")
      .replace(/^"/, "")
      .replace(/"$/, "")
      .replaceAll('\\"', '"');
    throw new Error(msg || "Renderer error");
  }
  return stdout;
}

function parseCuesFile(): { name: string; spec: string }[] {
  if (!existsSync(CUES_FILE)) return [];
  const items: { name: string; spec: string }[] = [];
  for (const line of readFileSync(CUES_FILE, "utf8").split(/\r?\n/)) {
    const s = line.trim();
    if (!s || s.startsWith("#") || !s.includes(":")) continue;
    const colon = s.indexOf(":");
    const name = s.slice(0, colon).trim();
    const spec = s.slice(colon + 1).trim().split(/\s+/).join(" ");
    items.push({ name, spec });
  }
  return items;
}

async function withTempDir<T>(prefix: string, fn: (dir: string) => Promise<T>): Promise<T> {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  try {
    return await fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function jsonResp(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
    },
  });
}

function wavResp(bytes: Uint8Array, filename: string): Response {
  return new Response(bytes, {
    status: 200,
    headers: {
      "Content-Type": "audio/wav",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
      "Content-Disposition": `attachment; filename="${filename}"`,
    },
  });
}

function checkOrigin(req: Request, port: number): boolean {
  const origin = req.headers.get("origin");
  if (!origin) return true;
  return origin === `http://127.0.0.1:${port}` || origin === `http://localhost:${port}`;
}

function inRange(v: number, lo: number, hi: number): boolean {
  return Number.isFinite(v) && v >= lo && v <= hi;
}

async function main() {
  const port = parsePort(Bun.argv.slice(2));

  // Build the Rust release binary before serving.
  const cargo = Bun.which("cargo") ?? join(process.env.HOME ?? "", ".cargo/bin/cargo");
  const build = Bun.spawnSync([cargo, "build", "--release", "--bin", "r2d2"], {
    cwd: ROOT,
    stdout: "inherit",
    stderr: "inherit",
  });
  if (build.exitCode !== 0) process.exit(build.exitCode ?? 1);

  const moods = new Set((await runR2d2(["list"])).trim().split(/\r?\n/).filter(Boolean));
  const cues = new Set((await runR2d2(["list-cues"])).trim().split(/\r?\n/).filter(Boolean));

  const staticMap: Record<string, [string, string]> = {
    "/": ["index.html", "text/html; charset=utf-8"],
    "/cues": ["cues.html", "text/html; charset=utf-8"],
    "/hum": ["hum.html", "text/html; charset=utf-8"],
    "/style.css": ["style.css", "text/css; charset=utf-8"],
    "/stage.js": ["stage.js", "application/javascript; charset=utf-8"],
  };

  Bun.serve({
    hostname: "127.0.0.1",
    port,
    async fetch(req) {
      const url = new URL(req.url);
      const path = url.pathname;

      if (req.method === "GET") {
        if (path === "/api/character") {
          const text = existsSync(CHARACTER) ? readFileSync(CHARACTER, "utf8") : "";
          const counts: Record<string, number> = Object.fromEntries(EVENTS.map((e) => [e, 0]));
          for (const line of text.split(/\r?\n/)) {
            const s = line.trim();
            if (s && !s.startsWith("#") && s.includes(":")) {
              const ev = s.slice(0, s.indexOf(":")).trim();
              if (ev in counts) counts[ev]++;
            }
          }
          return jsonResp(200, { events: [...EVENTS], counts });
        }

        if (path === "/api/cues-bank") {
          return jsonResp(200, { cues: parseCuesFile() });
        }

        if (path in staticMap) {
          const [file, mime] = staticMap[path];
          return new Response(Bun.file(join(ROOT, "web", file)), {
            status: 200,
            headers: {
              "Content-Type": mime,
              "Cache-Control": "no-store",
              "X-Content-Type-Options": "nosniff",
            },
          });
        }

        if (path === "/audition" || path === "/audition/") {
          return Response.redirect(`http://127.0.0.1:${port}/`, 302);
        }

        return jsonResp(404, { error: "Not found" });
      }

      if (req.method !== "POST") {
        return jsonResp(405, { error: "Method not allowed" });
      }

      if (!checkOrigin(req, port)) {
        return jsonResp(403, { error: "Use the local studio page" });
      }

      const ct = (req.headers.get("content-type") ?? "").split(";")[0].trim();

      try {
        if (path === "/api/hum" || path === "/api/capture") {
          if (ct !== "audio/wav") return jsonResp(415, { error: "Expected audio/wav" });
          const raw = new Uint8Array(await req.arrayBuffer());
          if (raw.byteLength <= 44 || raw.byteLength > 2_000_000) {
            throw new Error("Recording must be under 8 seconds");
          }
          const register = Number(url.searchParams.get("register") ?? "1.0");
          const range = Number(url.searchParams.get("range") ?? (path === "/api/hum" ? "1.6" : "1.5"));
          const seed = Number(url.searchParams.get("seed") ?? (path === "/api/hum" ? "3" : "2"));
          if (
            !inRange(register, 0.75, 1.25) ||
            !inRange(range, 0.5, 3) ||
            !Number.isInteger(seed) ||
            seed < 0 ||
            seed > 0xffffffff
          ) {
            throw new Error("Invalid register, range, or seed");
          }

          if (path === "/api/hum") {
            return await withTempDir("poppy-hum-", async (dir) => {
              const inWav = join(dir, "in.wav");
              const outWav = join(dir, "out.wav");
              const keysFile = join(dir, "keys.json");
              writeFileSync(inWav, raw);
              const outStats = await runR2d2([
                "hum", inWav, outWav,
                "--keys", keysFile,
                "--register", String(register),
                "--range", String(range),
                "--seed", "1", "--rate", "48000",
              ]);
              const base = seed > 1 ? seed : 3;
              const variations = await Promise.all(
                [0, 8, 26].map(async (offset) => {
                  const vseed = ((base + offset) | 2) >>> 0;
                  const vout = join(dir, `var-${vseed}.wav`);
                  await runR2d2([
                    "hum", inWav, vout,
                    "--register", String(register),
                    "--range", String(range),
                    "--seed", String(vseed), "--rate", "48000",
                  ]);
                  return { seed: vseed, wav: Buffer.from(readFileSync(vout)).toString("base64") };
                }),
              );
              return jsonResp(200, {
                wav: Buffer.from(readFileSync(outWav)).toString("base64"),
                variations,
                keys: readFileSync(keysFile, "utf8"),
                stats: outStats.trim().split(/\s+/).slice(1).join(" "),
              });
            });
          }

          return await withTempDir("poppy-capture-", async (dir) => {
            const inWav = join(dir, "in.wav");
            const outWav = join(dir, "out.wav");
            const specFile = join(dir, "spec.json");
            writeFileSync(inWav, raw);
            const outStats = await runR2d2([
              "capture", inWav, outWav,
              "--spec", specFile,
              "--register", String(register),
              "--range", String(range),
              "--seed", String(seed), "--rate", "48000",
            ]);
            const meta = JSON.parse(readFileSync(specFile, "utf8"));
            return jsonResp(200, {
              wav: Buffer.from(readFileSync(outWav)).toString("base64"),
              spec: meta.spec,
              gain: meta.gain,
              knots: meta.knots,
              stats: outStats.trim().split(/\s+/).slice(1).join(" "),
            });
          });
        }

        if (
          ![
            "/api/gen", "/api/render", "/api/cue", "/api/patch",
            "/api/cues-bank", "/api/scene", "/api/scene-sync",
            "/api/character", "/api/character-clear",
          ].includes(path)
        ) {
          return jsonResp(404, { error: "Not found" });
        }

        if (ct !== "application/json") return jsonResp(415, { error: "Expected application/json" });
        const rawText = await req.text();
        if (rawText.length === 0 || rawText.length > 8192) throw new Error("Invalid request size");
        const data = JSON.parse(rawText);
        if (!data || typeof data !== "object" || Array.isArray(data)) {
          throw new Error("Expected JSON object");
        }

        if (path === "/api/gen") {
          const act = String(data.act ?? "");
          const energy = Number(data.energy ?? 0.5);
          const duration = Number(data.duration ?? 0);
          const seed = Number(data.seed ?? 1);
          if (
            !ACTS.has(act) ||
            !inRange(energy, 0, 1) ||
            !(duration === 0 || inRange(duration, 200, 3500)) ||
            !Number.isInteger(seed) ||
            seed < 0 ||
            seed > 0xffffffff
          ) {
            throw new Error("Invalid act, energy, duration, or seed");
          }
          return await withTempDir("poppy-gen-", async (dir) => {
            const wav = join(dir, "gen.wav");
            const extra = duration >= 200 ? ["--duration", String(duration)] : [];
            await runR2d2(["gen", wav, "--act", act, "--energy", String(energy), "--seed", String(seed), "--rate", "48000", ...extra]);
            return wavResp(readFileSync(wav), `poppy-${act}-s${seed}.wav`);
          });
        }

        if (path === "/api/render") {
          const mood = String(data.mood ?? "");
          const seed = Number(data.seed ?? 1);
          if (!moods.has(mood) || !Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) {
            throw new Error("Invalid mood or seed");
          }
          return await withTempDir("poppy-mood-", async (dir) => {
            const wav = join(dir, "mood.wav");
            await runR2d2(["render", mood, wav, "--seed", String(seed), "--rate", "48000"]);
            return wavResp(readFileSync(wav), `poppy-${mood}-s${seed}.wav`);
          });
        }

        if (path === "/api/cue") {
          const mood = String(data.mood ?? "");
          const seed = Number(data.seed ?? 1);
          const pitch = Number(data.pitch ?? 1.0);
          const gain = Number(data.gain ?? 1.0);
          if (!cues.has(mood) || !inRange(pitch, 0.5, 2) || !inRange(gain, 0, 1)) {
            throw new Error("Invalid cue settings");
          }
          return await withTempDir("poppy-cue-", async (dir) => {
            const wav = join(dir, "cue.wav");
            await runR2d2(["cue", mood, wav, "--pitch", String(pitch), "--gain", String(gain), "--seed", String(seed), "--rate", "48000"]);
            return wavResp(readFileSync(wav), `poppy-${mood}.wav`);
          });
        }

        if (path === "/api/patch") {
          const target = String(data.spec || data.name || "").trim();
          if (!target || target.length > 240) throw new Error("Provide a cue name or patch spec");
          const seed = Number(data.seed ?? 2);
          const semitones = Number(data.semitones ?? 0);
          const focus = Boolean(data.focus);
          const anticipate = Boolean(data.anticipate);
          if (
            !Number.isInteger(seed) ||
            seed < 0 ||
            seed > 0xffffffff ||
            !Number.isInteger(semitones) ||
            semitones < -12 ||
            semitones > 12
          ) {
            throw new Error("Invalid seed or semitones");
          }
          const args = ["--seed", String(seed), "--semitones", String(semitones), "--rate", "48000"];
          if (data.material !== undefined && data.material !== null) {
            const mat = Number(data.material);
            if (!inRange(mat, 0, 1)) throw new Error("Invalid material");
            args.push("--material", String(mat));
          }
          if (data.bounce !== undefined && data.bounce !== null) {
            const bnc = Number(data.bounce);
            if (!inRange(bnc, 0, 1)) throw new Error("Invalid bounce");
            args.push("--bounce", String(bnc));
          }
          if (focus) args.push("--focus");
          if (anticipate) args.push("--anticipate");
          if (existsSync(CUES_FILE)) args.push("--cues", CUES_FILE);

          return await withTempDir("poppy-patch-", async (dir) => {
            const wav = join(dir, "patch.wav");
            const sync = join(dir, "sync.json");
            await runR2d2(["patch", target, wav, "--sync", sync, ...args]);
            const bytes = readFileSync(wav);
            if (data.format === "wav") return wavResp(bytes, "poppy-cue.wav");
            return jsonResp(200, {
              wav: Buffer.from(bytes).toString("base64"),
              sync: existsSync(sync) ? JSON.parse(readFileSync(sync, "utf8")) : [],
            });
          });
        }

        if (path === "/api/cues-bank") {
          const name = String(data.name ?? "").trim().toLowerCase();
          const spec = String(data.spec ?? "").trim().split(/\s+/).join(" ");
          if (!name || !/^[a-z0-9-]+$/.test(name) || name.length > 32) {
            throw new Error("Cue name must be lowercase letters, digits, or hyphens");
          }
          await withTempDir("poppy-cuebank-", async (dir) => {
            const checkWav = join(dir, "check.wav");
            await runR2d2(["patch", spec, checkWav, "--rate", "48000"]);
            const before = existsSync(CUES_FILE) ? readFileSync(CUES_FILE, "utf8") : "";
            const lines: string[] = [];
            let replaced = false;
            for (const l of before.split(/\r?\n/)) {
              const st = l.trim();
              if (st && !st.startsWith("#") && st.includes(":") && st.slice(0, st.indexOf(":")).trim() === name) {
                lines.push(`${name}: ${spec}`);
                replaced = true;
              } else {
                lines.push(l);
              }
            }
            if (!replaced) lines.push(`${name}: ${spec}`);
            const after = lines.join("\n").trimEnd() + "\n";
            const candidate = join(dir, "poppy.cues");
            writeFileSync(candidate, after);
            await runR2d2(["patch", name, checkWav, "--cues", candidate, "--rate", "48000"]);
            writeFileSync(CUES_FILE, after);
          });
          return jsonResp(200, { name, cues: parseCuesFile() });
        }

        if (path === "/api/scene" || path === "/api/scene-sync") {
          const script = data.script;
          const seed = Number(data.seed ?? 7);
          const focus = Boolean(data.focus);
          if (typeof script !== "string" || !Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) {
            throw new Error("Send a script and integer seed");
          }
          return await withTempDir("poppy-scene-", async (dir) => {
            const wav = join(dir, "scene.wav");
            const sync = join(dir, "sync.json");
            const extra: string[] = [];
            if (existsSync(CHARACTER)) extra.push("--sounds", CHARACTER);
            if (existsSync(CUES_FILE)) extra.push("--cues", CUES_FILE);
            if (focus) extra.push("--focus");
            await runR2d2(["scene", wav, script, "--seed", String(seed), "--rate", "48000", "--sync", sync, ...extra]);
            const bytes = readFileSync(wav);
            if (path === "/api/scene-sync") {
              return jsonResp(200, {
                wav: Buffer.from(bytes).toString("base64"),
                sync: existsSync(sync) ? JSON.parse(readFileSync(sync, "utf8")) : [],
              });
            }
            return wavResp(bytes, `poppy-scene-s${seed}.wav`);
          });
        }

        if (path === "/api/character-clear") {
          const ev = String(data.event ?? "");
          if (!(EVENTS as readonly string[]).includes(ev)) throw new Error("Unknown event");
          const before = existsSync(CHARACTER) ? readFileSync(CHARACTER, "utf8") : "";
          const kept = before.split(/\r?\n/).filter((l) => l.split(":", 1)[0].trim() !== ev);
          writeFileSync(CHARACTER, kept.join("\n") + (kept.length ? "\n" : ""));
          return jsonResp(200, { event: ev, takes: 0 });
        }

        if (path === "/api/character") {
          const ev = String(data.event ?? "");
          const keys = data.keys;
          if (
            !(EVENTS as readonly string[]).includes(ev) ||
            !Array.isArray(keys) ||
            keys.length < 2 ||
            keys.length > 40 ||
            !keys.every(
              (k) =>
                k &&
                typeof k === "object" &&
                typeof k.ms === "number" &&
                typeof k.hz === "number" &&
                typeof k.pressure === "number" &&
                Number.isFinite(k.ms) &&
                Number.isFinite(k.hz) &&
                Number.isFinite(k.pressure),
            )
          ) {
            throw new Error("Send a valid event and keys from a hum");
          }
          const line =
            `${ev}: ` +
            keys.map((k: { ms: number; hz: number; pressure: number }) => `${k.ms} ${k.hz} ${k.pressure}`).join(", ");
          const before = existsSync(CHARACTER) ? readFileSync(CHARACTER, "utf8") : "";
          const after = before + (!before || before.endsWith("\n") ? "" : "\n") + line + "\n";
          await withTempDir("poppy-char-", async (dir) => {
            const candidate = join(dir, "poppy.character");
            writeFileSync(candidate, after);
            await runR2d2(["scene", join(dir, "check.wav"), `0 ${ev}`, "--sounds", candidate]);
          });
          writeFileSync(CHARACTER, after);
          const takes = after.split(/\r?\n/).filter((l) => l.split(":", 1)[0].trim() === ev).length;
          return jsonResp(200, { event: ev, takes });
        }

        return jsonResp(404, { error: "Not found" });
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        return jsonResp(400, { error: msg });
      }
    },
  });

  console.log(`Poppy Sound Studio: http://127.0.0.1:${port} — Ctrl+C to stop`);
}

main();
