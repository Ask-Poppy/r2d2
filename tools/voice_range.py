#!/usr/bin/env python3
"""Export a small audition matrix for the three-input Poppy engine (stdlib only)."""
import hashlib
import json
import math
from pathlib import Path
import struct
import subprocess
import wave

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/range'


def measures(file):
    with wave.open(str(file)) as w:
        rate = w.getframerate()
        raw = w.readframes(w.getnframes())
    samples = [v[0] / 32768 for v in struct.iter_unpack('<h', raw)]
    rms = math.sqrt(sum(v*v for v in samples) / len(samples))
    return dict(duration_seconds=len(samples)/rate, peak=max(abs(v) for v in samples),
                rms_dbfs=20*math.log10(rms), sha256=hashlib.sha256(file.read_bytes()).hexdigest())


def main():
    subprocess.run(['cargo', 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True)
    binary = ROOT / 'target/release/r2d2'
    OUT.mkdir(parents=True, exist_ok=True)
    takes, rows = [], []
    for i, (energy, label) in enumerate([(0., 'Sleepy'), (.5, 'Engaged'), (1., 'Excited')]):
        cells = []
        for j, inflection in enumerate([-1., 0., 1.]):
            players = []
            for seed in [42, 1901]:
                name = f'e{i}-i{j}-s{seed}.wav'
                values = dict(energy=energy, inflection=inflection, duration=1400, seed=seed)
                args = [str(binary), 'voice', str(OUT/name)]
                for k, v in values.items(): args.extend(['--'+k, str(v)])
                subprocess.run(args, check=True, capture_output=True)
                takes.append(dict(file=name, settings=values, **measures(OUT/name)))
                players.append(f'<label>Take {seed}<audio controls preload="none" src="{name}" aria-label="{label}, inflection {inflection}, take {seed}"></audio></label>')
            cells.append('<td>'+''.join(players)+'</td>')
        rows.append(f'<tr><th scope="row">{label}<small>Energy {energy}</small></th>'+''.join(cells)+'</tr>')
    comparisons, comparison_rows = [], []
    moods = subprocess.check_output([str(binary), 'list'], text=True).splitlines()
    for mood in moods:
        old = ROOT / f'output/before-performer/{mood}.wav'
        new = OUT / f'{mood}-after.wav'
        subprocess.run([str(binary), 'say', mood, str(new)], check=True, capture_output=True)
        record = dict(mood=mood, after=measures(new))
        if old.is_file():
            before = OUT / f'{mood}-before.wav'
            before.write_bytes(old.read_bytes())
            record['before'] = measures(before)
            record['unchanged'] = before.read_bytes() == new.read_bytes()
            comparison_rows.append(f'<tr><th scope="row">{mood}<small>{"Preserved favourite" if record["unchanged"] else "Redesigned phrasing"}</small></th><td><audio controls preload="none" src="{before.name}" aria-label="Before {mood}"></audio></td><td><audio controls preload="none" src="{new.name}" aria-label="After {mood}"></audio></td></tr>')
        comparisons.append(record)
    assert all(c['unchanged'] for c in comparisons if c['mood'] in ('yawn','awake','shaken','sad','bored')), 'Favourite voices changed'
    assert all(not c['unchanged'] for c in comparisons if c['mood'] not in ('yawn','awake','shaken','sad','bored')), 'An expression was not redesigned'
    source_hashes = {str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest()
                     for p in sorted((ROOT/'src').rglob('*.rs'))}
    (OUT/'manifest.json').write_text(json.dumps(dict(
        source_sha256=source_hashes, takes=takes, comparisons=comparisons,
        note='Poppy design exploration, not measured film voices. Default identity, firmware 35% preview gain. No per-file loudness normalization.'), indent=2)+'\n')
    (OUT/'index.html').write_text('''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Poppy · voice range</title><style>
:root{color-scheme:dark}*{box-sizing:border-box}body{font:16px/1.6 system-ui;background:#101a1c;color:#e5eeeb;max-width:1200px;margin:auto;padding:40px 24px}h1{font-size:40px;line-height:1.1}p,small{color:#a9bfba}a{color:#c8e8a4}table{border-collapse:collapse;width:100%;min-width:750px}td,th{text-align:left;vertical-align:top;border-bottom:1px solid #304441;padding:16px 12px}th{width:16%}td{min-width:220px}audio{display:block;width:100%;max-width:310px;margin:6px 0 12px}small{display:block;font-size:12px}label{font-size:12px;color:#a9bfba}.scroll{overflow:auto}section{margin:32px 0}details{margin-top:40px}
</style><h1>One voice. Room to express.</h1>
<p>Every cell uses the same Poppy engine and 1.4 seconds. Move down for more energy; move right for a rising inflection. Two takes show how phrasing varies while the direction stays the same.</p>
<p><a href="http://127.0.0.1:8765/trials">Compare the seven rebuilt voices →</a></p><p><a href="http://127.0.0.1:8765/#free-compose">Compose your own →</a> · <a href="http://127.0.0.1:8765/showcase">Character scene</a></p>
<section class="scroll"><table><thead><tr><th>Energy</th><th>Falling · −1</th><th>Level · 0</th><th>Questioning · +1</th></tr></thead><tbody>'''
        + ''.join(rows) + '''</tbody></table></section>
<details open><summary>Before and after the voice rebuild</summary><p>All twelve named expressions, at default identity, natural intensity and take 1. Yawn, awake, shaken, sad and bored retain their exact samples. The other seven have been rebuilt with contrasting vocal actions. Compare phrasing and texture; these players are not loudness-matched.</p><div class="scroll"><table><thead><tr><th>Expression</th><th>Before</th><th>Now</th></tr></thead><tbody>'''
        + ''.join(comparison_rows) + '''</tbody></table></div></details>
<p>These are original procedural Poppy performances. The cinematic references inform the approach to character, not the recorded content. No sound plays until you choose it.</p>
<p><a href="manifest.json">Settings, measurements and source hashes</a></p>
<script>document.addEventListener('play',e=>document.querySelectorAll('audio').forEach(a=>{if(a!==e.target)a.pause()}),true)</script></html>''')
    print(f'Voice range: {OUT/"index.html"} ({len(takes)} free takes, {len(comparisons)} before/after pairs)')


if __name__ == '__main__': main()
