#!/usr/bin/env python3
"""Build a repeatable, locally reviewed audio-brand audition from real Rust PCM."""
import array
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from performer_trials import digest, metrics, read, write

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / 'output/before-brand'
OUT = ROOT / 'output/brand-audition'
ANCHORS = ['yawn', 'awake', 'shaken', 'sad', 'bored']
MOMENTS = {
    'ready': 'You touch Poppy to start. It acknowledges that it is listening.',
    'curious': 'You show Poppy something unexpected. It has a small question.',
    'happy': 'Something playful happens. Poppy enjoys the moment with you.',
    'alarm': 'A timer you requested is up. Poppy calls for your attention.',
    'celebrate': 'You finish something you worked on. Poppy shares the delight.',
    'wrong': 'An action did not work. Poppy acknowledges it and leaves room to retry.',
    'waiting': 'Poppy is visibly busy with an action you requested. A small cue, then room.',
    # The favourites vary more per seed (seed 1 stays the approved take).
    'yawn': 'Poppy is sleepy. Same yawn, a different performance each time?',
    'awake': 'Poppy wakes up. Same character, a different performance each time?',
    'shaken': 'Poppy is shaken about. Same reaction, a different performance each time?',
    'sad': 'Something sad happens. Same sigh, a different performance each time?',
    'bored': 'Nothing is happening. Same exhale, a different performance each time?',
}
SEEDS = [2, 42, 1901]  # seed 1 is locked identical in both versions


def main():
    global OUT, BASE
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=OUT, help='Use a fresh folder for a new review; never overwrite a reviewed deck.')
    parser.add_argument('--base', type=Path, default=BASE, help='Frozen previous source with manifest.json source_sha256.')
    args = parser.parse_args()
    OUT, BASE = args.out.resolve(), args.base.resolve()
    if (OUT/'manifest.json').exists():
        old = json.loads((OUT/'manifest.json').read_text())
        if (ROOT/'output/listening-reviews'/old['id']).exists():
            raise SystemExit('This deck has listening decisions. Keep it frozen; choose a fresh --out folder for a new audition.')
    frozen = json.loads((BASE / 'manifest.json').read_text())
    for name, sha in frozen['source_sha256'].items():
        assert digest(BASE / name) == sha, f'Changed baseline: {name}'
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(['cargo', 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True)
    # Build archived source, rather than trusting a stale executable.
    subprocess.run(['cargo', 'build', '--release', '--manifest-path', str(BASE/'Cargo.toml'),
                    '--target-dir', str(OUT/'baseline-build'), '--bin', 'r2d2'], check=True)
    binaries = {'previous': OUT/'baseline-build/release/r2d2', 'candidate': ROOT/'target/release/r2d2'}
    files = {}

    def render(mood, version, seed, intensity=.5, prefix=None):
        name = f'{prefix or mood}-{version}-{seed}.wav'
        subprocess.run([str(binaries[version]), 'say', mood, str(OUT/name),
                        '--seed', str(seed), '--intensity', str(intensity)], check=True, capture_output=True)
        samples = read(OUT/name)
        assert samples[0] == samples[-1] == 0
        assert 0 < max(map(abs, samples)) < 27300*.35
        files[name] = dict(sha256=digest(OUT/name), mood=mood, version=version,
                           seed=seed, intensity=intensity, **metrics(samples))
        return name, samples

    anchors = []
    for mood in ANCHORS:
        name, _ = render(mood, 'candidate', 1)
        # Seed 1 is the approved take; other seeds now vary by Simon's request.
        for seed in [1]:
            a, _ = render(mood, 'previous', seed)
            b, _ = render(mood, 'candidate', seed)
            assert (OUT/a).read_bytes() == (OUT/b).read_bytes(), (mood, seed)
        anchors.append(dict(mood=mood, file=name))

    comparisons = []
    for mood, context in MOMENTS.items():
        takes = []
        for seed in SEEDS:
            pair = {version: render(mood, version, seed) for version in binaries}
            quietest = min(metrics(pcm)['active_rms'] for _, pcm in pair.values())
            variants = {}
            for version, (name, samples) in pair.items():
                gain = quietest / metrics(samples)['active_rms']
                assert 0 < gain <= 1.000001
                matched = array.array('h', (round(s * gain) for s in samples))
                match_name = name.replace('.wav', '-matched.wav')
                write(OUT/match_name, matched)
                files[match_name] = dict(sha256=digest(OUT/match_name), comparison_gain=gain, **metrics(matched))
                # 1%: 16-bit rounding of quiet takes misses 0.3%; both are far below audibility.
                assert abs(metrics(matched)['active_rms']/quietest - 1) < .01
                variants[version] = dict(original=name, matched=match_name)
            takes.append(dict(seed=seed, variants=variants))
        comparisons.append(dict(id=mood, title=mood.capitalize(), context=context, takes=takes))

    # Heard together, the voice must also survive recurrence and natural space.
    # No spoken dialogue, automatic behavior or implied emotion recognition.
    scenes = [
        ('everyday', 'A small exchange', 'Notice → listen → wonder → enjoy → settle. Does this sound like one character?',
         [('awake', .5, 42, 2.0), ('ready', .5, 1, 2.5), ('curious', .4, 1901, 3.0),
          ('happy', .45, 42, 3.0), ('yawn', .4, 1, 1.0)]),
        ('retry', 'Try, then succeed', 'An unsuccessful action, room to try again, then a shared celebration. Does the emotional scale fit?',
         [('wrong', .4, 42, 3.0), ('curious', .35, 1, 4.0), ('celebrate', .6, 1901, 1.0)]),
        ('repeat', 'Repeated acknowledgement', 'Eight ready takes, two seconds apart. Listen for fatigue and identity. This is a stress test, not proposed product timing.',
         [('ready', .5, seed, 2.0) for seed in [1, 42, 1901, 77, 92, 123, 800, 1024]]),
    ]
    scene_records = []
    for sid, title, context, events in scenes:
        variants = {}
        for version in binaries:
            joined = array.array('h'); timeline = []
            for i, (mood, intensity, seed, gap) in enumerate(events):
                name, samples = render(mood, version, seed, intensity, f'{sid}-{i}')
                timeline.append(dict(at_seconds=len(joined)/44100, mood=mood, file=name, silence_after_s=gap))
                joined.extend(samples)
                joined.extend(array.array('h', [0]) * round(gap*44100))
            name = f'{sid}-{version}.wav'
            write(OUT/name, joined)
            files[name] = dict(sha256=digest(OUT/name), timeline=timeline, **metrics(joined))
            variants[version] = dict(original=name, matched=name)
        scene_records.append(dict(id=sid, title=title, context=context, takes=[dict(seed=1, variants=variants)], scene=True))

    sources = {str(p.relative_to(ROOT)): digest(p) for p in sorted((ROOT/'src').rglob('*.rs'))}
    manifest = dict(schema=1, sources=sources, baseline_sources=frozen['source_sha256'],
                    anchors=anchors, comparisons=comparisons, scenes=scene_records, files=files,
                    matching='Single expressions: 20 ms active RMS, gate at 10% of maximum window RMS, attenuation only. Approximate level matching, not equal perceived loudness. Scenes always retain engine levels.',
                    status='Listening candidate; no human preference recorded by this generator.',
                    reproduce=f'python3 tools/brand_audition.py --base {BASE.relative_to(ROOT)} --out {OUT.relative_to(ROOT)}')
    manifest['id'] = hashlib.sha256(json.dumps(manifest, sort_keys=True).encode()).hexdigest()[:20]
    (OUT/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    print(f'Brand audition {manifest["id"]}: 25 preserved anchor comparisons, 21 expression pairs, 3 scene pairs. {OUT}')


if __name__ == '__main__':
    main()
