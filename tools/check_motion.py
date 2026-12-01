#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Goal criterion 1 (pitch motion): every expression's pitch keeps moving like the
recordings. Renders each mood (3 seeds) and generated intents with the real binary;
fails any measurable take that sits flat more than BAND of the time."""
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from alive_metrics import motion  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / 'target/release/r2d2'
BAND = 0.15  # recordings measure 0-2% flat
MOODS = ['awake', 'yawn', 'shaken', 'ready', 'curious', 'happy', 'sad', 'alarm',
         'celebrate', 'wrong', 'waiting', 'bored']
INTENTS = {'calm-sad': ['--energy', '0.2', '--mood', '-0.8', '--duration', '1500'],
           'curious-question': ['--energy', '0.6', '--mood', '0.5', '--question', '--duration', '1100'],
           'excited': ['--energy', '0.9', '--mood', '0.3', '--duration', '1800']}

subprocess.run(['cargo', 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True, capture_output=True)
failed = 0
with tempfile.TemporaryDirectory() as folder:
    jobs = [(m, ['say', m]) for m in MOODS] + [(n, ['gen'] + a) for n, a in INTENTS.items()]
    for name, args in jobs:
        cells = []
        for seed in (1, 2, 3):
            out = Path(folder) / f'{name}-{seed}.wav'
            cmd = [str(BIN), args[0]] + args[1:2] + [str(out)] if args[0] == 'say' else [str(BIN), 'gen', str(out)] + args[1:]
            subprocess.run(cmd + ['--seed', str(seed)], check=True, capture_output=True)
            m = motion(out)
            if m is None:
                cells.append('  n/a')
            else:
                bad = m['flat'] > BAND
                failed += bad
                cells.append(f"{m['flat']:4.0%}{'!' if bad else ' '}")
        print(f'{name:18}', ' '.join(cells))
print(f'{failed} measurable takes sit flat more than {BAND:.0%} of the time')
sys.exit(1 if failed else 0)
