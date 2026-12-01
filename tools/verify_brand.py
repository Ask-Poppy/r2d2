#!/usr/bin/env python3
"""Pin the implemented listening decisions to the actual reviewed audio."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
REVIEW_ID = '234302f9ca5983963014'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    archive = ROOT / 'output/listening-reviews' / REVIEW_ID
    export = json.loads((archive.parent/f'poppy-listening-{REVIEW_ID}.json').read_text())
    manifest = json.loads((archive/'audio/manifest.json').read_text())
    assert export['manifest'] == manifest
    for name, sha in manifest['sources'].items():
        assert digest(archive/name) == sha
    # Both-work is a tie, not evidence that the candidate won.
    selected = dict(ready='previous', curious='candidate', happy='candidate',
                    alarm='candidate', celebrate='candidate', wrong='candidate')
    expected_votes = dict(ready='A', curious='both', happy='both', alarm='B',
                          celebrate='B', wrong='B', waiting='neither')
    for mood, vote in expected_votes.items():
        row = export['review']['responses'][f'{mood}:1:matched']
        assert row['choice'] == vote and not row['versions_revealed_at_rating']
        if row['preferred_version']:
            assert row['preferred_version'] == selected[mood]
    checked = []
    with tempfile.TemporaryDirectory(prefix='poppy-brand-') as directory:
        wav = Path(directory)/'take.wav'
        requests = [(m, v, s) for m, v in selected.items() for s in [1,42,1901]]
        requests += [(m, 'candidate', s) for m in ['yawn','awake','shaken','sad','bored']
                     for s in [0,1,42,1901,4294967295]]
        for mood, version, seed in requests:
            file = f'{mood}-{version}-{seed}.wav'
            assert digest(archive/'audio'/file) == manifest['files'][file]['sha256']
            subprocess.run([str(ROOT/'target/release/r2d2'), 'say', mood, str(wav),
                            '--seed', str(seed)], check=True, capture_output=True)
            assert wav.read_bytes() == (archive/'audio'/file).read_bytes(), file
            checked.append(dict(mood=mood, seed=seed, reviewed_version=version, sha256=digest(wav)))
        for seed in [1,42,1901]:
            subprocess.run([str(ROOT/'target/release/r2d2'), 'say', 'waiting', str(wav),
                            '--seed', str(seed)], check=True, capture_output=True)
            assert wav.read_bytes() == (ROOT/f'output/waiting-study/bored-presence-{seed}.wav').read_bytes(), 'Waiting must match the selected study direction'
    result = dict(review=REVIEW_ID, checked=checked, selected=selected,
                  waiting='Rejected both reviewed versions; selected bored-presence study direction matches production across three seeds; listener preference not recorded.',
                  source_sha256={str(p.relative_to(ROOT)):digest(p) for p in sorted((ROOT/'src').rglob('*.rs'))},
                  limits='The exact reviewed seed takes drive selection. Extra seeds pin implementations, not additional human approvals. No scene/repetition or physical-speaker acceptance recorded.')
    (ROOT/'output/brand-verification.json').write_text(json.dumps(result, indent=2)+'\n')
    print(f'PASS: {len(checked)} exact takes preserve the five favourites and listening decisions; 3 waiting takes match the selected study direction.')


if __name__ == '__main__': main()
