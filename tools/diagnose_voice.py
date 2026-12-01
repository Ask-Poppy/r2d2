#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "matplotlib==3.10.9"]
# ///
"""Compare actual composer controls; these are not audio pitch estimates or listening scores."""
import hashlib
import json
from pathlib import Path
import subprocess

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
import numpy as np

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/voice-diagnosis'


def smooth(t):
    return t*t*(3-2*t)


def curve(values, u):
    a, b, c = values
    return np.where(u < .5, a+(b-a)*smooth(2*u), b+(c-b)*smooth(2*u-1))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    raw = subprocess.check_output(['cargo', 'run', '--quiet', '--release', '--example', 'inspect_voice'], cwd=ROOT)
    (OUT/'controls.json').write_bytes(raw)
    controls = json.loads(raw)
    # Inspect every approved anchor alongside the replacements, not just two.
    plotted = ['Yawn', 'Awake', 'Shaken', 'Sad', 'Bored', 'Alarm', 'Celebrate']
    fig, axes = plt.subplots(5, len(plotted), figsize=(22, 10), constrained_layout=True, sharex='col', sharey='row')
    results = []
    for take in controls:
        rows, time = [], 0.
        for g in take['gestures']:
            n = max(2, round(g['duration_ms']))
            u = np.linspace(0, 1, n, endpoint=False)
            h0, h1 = np.array(g['harmonics'])
            harmonics = h0 + smooth(u)[:, None] * (h1-h0)
            rows.append(np.column_stack((time+u*g['duration_ms']/1000,
                curve(g['pitch'], u), curve(g['amplitude'], u)*g['level'],
                np.full(n, g['pulse_depth']), curve(g['pulse_hz'], u),
                harmonics[:, 0]/harmonics.sum(axis=1))))
            time += g['duration_ms']/1000
            if g['gap_ms']:
                rows.append(np.array([[time, np.nan, 0., np.nan, np.nan, np.nan]]))
                time += g['gap_ms']/1000
        x = np.concatenate(rows)
        active = x[:, 2] > .1
        gs = take['gestures']
        record = dict(mood=take['mood'], seed=take['seed'], duration_s=time,
            control_pitch_hz_active_min_max=[float(x[active,1].min()), float(x[active,1].max())],
            pulse_depth_min_max=[min(g['pulse_depth'] for g in gs), max(g['pulse_depth'] for g in gs)],
            active_fraction_low_pulse_depth=float(np.mean(x[active,3] < .4)),
            active_fraction_clear_core_and_low_pulse=float(np.mean((x[active,3] < .4) & (x[active,5] > .8))),
            median_fundamental_weight_share_active=float(np.median(x[active,5])),
            segment_duration_ms_min_max=[min(g['duration_ms'] for g in gs), max(g['duration_ms'] for g in gs)],
            segments=len(gs), oscillator_restarts=sum(not g['joined'] for g in gs))
        results.append(record)
        if take['seed'] != 1 or take['mood'] not in plotted:
            continue
        col = plotted.index(take['mood'])
        axes[0,col].set_title(take['mood'])
        for row in range(5):
            ax = axes[row,col]
            ax.plot(x[:,0], x[:,row+1], lw=1.6, color=['#2b728e','#168875','#bf6540','#8550a0'][col % 4])
            ax.grid(alpha=.18)
            if col == 0:
                ax.set_ylabel(['Pitch control (Hz)','Amplitude control','Pulse depth','Pulse rate (Hz)','Fundamental weight\n/ first four weights'][row])
            if row == 4:
                ax.set_xlabel('Time (seconds)')
        axes[0,col].set_ylim(80,1250)
        for row in (1,2,4): axes[row,col].set_ylim(-.03,1.03)
        axes[3,col].set_ylim(0,35)
    fig.suptitle('Poppy: approved references versus current musical voices · seed 1\nActual composer controls, before vibrato, pulse multiplication and output gain', fontsize=14)
    fig.savefig(OUT/'controls.png', dpi=150)
    plt.close(fig)
    sources = {str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted((ROOT/'src').rglob('*.rs'))}
    result = dict(source_sha256=sources, takes=results,
        method='Sampled composer controls at approximately 1 ms spacing. Active means amplitude control > 0.1, not acoustic loudness. Clear core means first-harmonic weight exceeds 80% of first four weights; fifth/seventh partials and noise are excluded. Low pulse depth means <0.4. Fractions are descriptive, not optimization targets.',
        limits='Default identity, three seeds, all twelve voices measured; five approved anchors plus alarm and celebration plotted. No listener ratings; no claim that these measures predict life, quality or emotion. Plots do not show actual PCM or modulation phase. No synthesis code or audio was changed by this diagnosis.')
    (OUT/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    for r in results:
        if r['seed']==1: print(json.dumps(r))
    print(OUT/'controls.png')


if __name__ == '__main__':
    main()
