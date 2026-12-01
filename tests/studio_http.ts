#!/usr/bin/env bun
/** End-to-end HTTP smoke test against a running `bun tools/studio.ts`. */

const BASE = "http://127.0.0.1:8765";

async function req(path: string, data?: unknown, expected = 200): Promise<Uint8Array> {
  const headers: Record<string, string> = { Origin: BASE };
  let body: string | undefined;
  if (data !== undefined) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(data);
  }
  const res = await fetch(BASE + path, {
    method: data === undefined ? "GET" : "POST",
    headers,
    body,
  });
  const bytes = new Uint8Array(await res.arrayBuffer());
  if (res.status !== expected) {
    throw new Error(`${path}: expected ${expected}, got ${res.status}: ${new TextDecoder().decode(bytes)}`);
  }
  return bytes;
}

function validateWav(bytes: Uint8Array) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const riff = new TextDecoder().decode(bytes.subarray(0, 4));
  const wave = new TextDecoder().decode(bytes.subarray(8, 12));
  const channels = dv.getUint16(22, true);
  const rate = dv.getUint32(24, true);
  const bits = dv.getUint16(34, true);
  const frames = (bytes.byteLength - 44) >> 1;
  if (riff !== "RIFF" || wave !== "WAVE" || channels !== 1 || bits !== 16 || rate !== 48000 || frames <= 200) {
    throw new Error(`Invalid WAV: ${riff}/${wave} ch=${channels} bits=${bits} rate=${rate} frames=${frames}`);
  }
}

for (const path of ["/", "/cues", "/hum", "/style.css", "/stage.js"]) {
  const html = new TextDecoder().decode(await req(path));
  if (!html || html.includes("/creature")) throw new Error(`Bad page ${path}`);
}
await req("/creature", undefined, 404);

const char = JSON.parse(new TextDecoder().decode(await req("/api/character")));
if (!Array.isArray(char.events) || !char.counts) throw new Error("Missing character data");

const bank = JSON.parse(new TextDecoder().decode(await req("/api/cues-bank"))).cues as {
  name: string;
  spec: string;
}[];
const expectedNames = ["step-done", "hint-nudge", "try-again", "idea-chime", "solved", "focus-bell"];
if (JSON.stringify(bank.map((c) => c.name)) !== JSON.stringify(expectedNames)) {
  throw new Error(`Unexpected cue bank: ${JSON.stringify(bank.map((c) => c.name))}`);
}

for (const act of ["hello", "acknowledge", "working", "got-it", "oops"]) {
  validateWav(await req("/api/gen", { act, energy: 0.5, duration: 0, seed: 7 }));
}
validateWav(await req("/api/gen", { act: "hello", energy: 0.75, duration: 650, seed: 11 }));

for (const cue of ["touch-click", "touch-down", "loading-tick", "confirm", "reset-warn"]) {
  validateWav(await req("/api/cue", { mood: cue, pitch: 1.0, gain: 1.0, seed: 2 }));
}

for (const item of bank) {
  const res = JSON.parse(
    new TextDecoder().decode(await req("/api/patch", { spec: item.spec, material: 0.5, bounce: 0.5, seed: 5 })),
  );
  validateWav(Uint8Array.from(Buffer.from(res.wav, "base64")));
}

await req("/api/gen", { act: "unknown", energy: 0.5, seed: 1 }, 400);
await req("/api/patch", { spec: "bad-spec", seed: 1 }, 400);

console.log("PASS: Soundboard, Cue Lab, Direct & Record, and all 6 vocal micro-cues verified via Bun");
