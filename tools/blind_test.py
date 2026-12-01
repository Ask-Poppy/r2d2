#!/usr/bin/env python3
"""Build the milestone 6 blind test from real Rust renders.

Recognition: 5 intents x 3 unreviewed seeds, under opaque names. A/B: today's
device voice (output/before-drift) vs the current voice. Answers stay in
key.json, which the studio never serves; only manifest.json reaches the page.
"""
import hashlib
import json
import random
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/blind-test'
BASE = ROOT / 'output/before-drift'
INTENTS = ['ready', 'curious', 'happy', 'wrong', 'thinking']
SEEDS = [3, 77, 512]  # never used in earlier listening rounds


def build():
    subprocess.run(['cargo', 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True)
    subprocess.run(['cargo', 'build', '--release', '--manifest-path', str(BASE / 'Cargo.toml'),
                    '--target-dir', str(OUT / 'baseline-build'), '--bin', 'r2d2'], check=True)
    return {'today': OUT / 'baseline-build/release/r2d2', 'new': ROOT / 'target/release/r2d2'}


def render(binary, intent, seed, salt):
    name = hashlib.sha256(f'{salt}:{intent}:{seed}'.encode()).hexdigest()[:12] + '.wav'
    if intent == 'thinking':
        # The thinking hold, as the creature performs it while a reply is pending.
        args = ['scene', str(OUT / name), '0 thinking', '--seed', str(seed)]
    else:
        args = ['say', intent, str(OUT / name), '--seed', str(seed)]
    subprocess.run([str(binary), *args], check=True, capture_output=True)
    return name


def main():
    if (OUT / 'results').is_dir() and any((OUT / 'results').iterdir()):
        raise SystemExit('This test has results. Keep it frozen; move it aside before rebuilding.')
    OUT.mkdir(parents=True, exist_ok=True)
    binaries = build()
    salt = random.SystemRandom().getrandbits(64)
    key, recognition = {}, []
    for intent in INTENTS:
        for seed in SEEDS:
            name = render(binaries['new'], intent, seed, salt)
            key[name] = intent
            recognition.append(name)
    pairs = []
    for intent in INTENTS[:4]:  # today's device has no thinking hold to compare
        names = {v: render(binaries[v], intent, SEEDS[0], f'{salt}:{v}') for v in binaries}
        for v, n in names.items():
            key[n] = f'{intent}/{v}'
        pairs.append([names['today'], names['new']])
    # Stored order must not reveal answers either; the page shuffles again.
    rng = random.SystemRandom()
    rng.shuffle(recognition)
    for pair in pairs:
        rng.shuffle(pair)
    manifest = dict(schema=1, id=hashlib.sha256(json.dumps(key, sort_keys=True).encode()).hexdigest()[:16],
                    intents=INTENTS, recognition=recognition, pairs=pairs)
    (OUT / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    (OUT / 'key.json').write_text(json.dumps(dict(id=manifest['id'], answers=key), indent=2) + '\n')
    (OUT / 'results').mkdir(exist_ok=True)
    print(f'Blind test {manifest["id"]}: {len(recognition)} recognition takes, {len(pairs)} A/B pairs. '
          f'Open http://127.0.0.1:8765/blind; put exported results in {OUT / "results"} and run tools/score_blind.py')


if __name__ == '__main__':
    main()
