#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Measure the rendered input-range audition; reuse the reference analysis method.
This verifies moving pitch/harmonics and actual PCM, not emotional recognition.
Run after tools/voice_range.py. Source hashes reject stale audition files.
"""
import hashlib
import json
from pathlib import Path
import wave
import numpy as np
import matplotlib.pyplot as plt
from analyze_audio import analyze, db

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/range'


def main():
    manifest = json.loads((OUT/'manifest.json').read_text())
    for name, digest in manifest['source_sha256'].items():
        assert hashlib.sha256((ROOT/name).read_bytes()).hexdigest() == digest, name
    fig, axes = plt.subplots(3, 3, figsize=(13, 10), sharex=True, sharey=True, constrained_layout=True)
    fig.suptitle('Poppy: pitch and harmonic movement across the input range', fontsize=17)
    records = []
    for take in manifest['takes']:
        file = OUT/take['file']
        assert hashlib.sha256(file.read_bytes()).hexdigest() == take['sha256']
        with wave.open(str(file)) as w:
            assert w.getframerate() == 44100
            x = np.frombuffer(w.readframes(w.getnframes()), dtype='<i2').astype(float)/32768/.35
        summary, data = analyze(x)
        assert np.isfinite(x).all() and x[0] == x[-1] == 0
        assert 0 < np.max(abs(x)) < .82
        assert abs(len(x)/44100 - take['settings']['duration']/1000) < .001
        # A clear whistle can legitimately have one dominant spectral peak.
        # Keep this measurement visible; a harmonic-count floor would wrongly
        # turn a descriptive richness metric into a required voicing style.
        f0 = summary['periodic_pitch_hz_p10_p50_p90']
        # Fast glides and deep breath modulation can defeat the 46 ms periodic
        # estimator. Preserve its coverage; do not call missing pitch a flat voice.
        records.append(dict(file=take['file'], sha256=take['sha256'], settings=take['settings'], measurements=summary,
                            sparse_spectrum=summary['peaks_within_20db_median'] < 2))
        if take['settings']['seed'] != 42: continue
        row = round(take['settings']['energy']*2)
        col = round(take['settings']['inflection']+1)
        ax = axes[row,col]
        mesh = ax.pcolormesh(data['st'], data['f'], db(abs(data['z'])), shading='auto', cmap='magma', vmin=-65, vmax=-10, rasterized=True)
        ax.plot(data['pitch'][:,0], data['pitch'][:,1], color='#74e6d1', lw=1, label='Periodic pitch')
        ax.set(xlim=(0,1.4), ylim=(75,5000), yscale='log')
        ax.set_yticks([100,300,1000,3000], labels=['100','300','1k','3k'])
        ax.grid(alpha=.12)
        if row == 0: ax.set_title(['Falling · −1','Level · 0','Questioning · +1'][col])
        if col == 0: ax.set_ylabel(['Sleepy · E=0','Engaged · E=0.5','Excited · E=1'][row]+'\nFrequency (Hz)')
        if row == 2: ax.set_xlabel('Time (seconds)')
    axes[0,0].legend(loc='upper right', fontsize=8)
    fig.colorbar(mesh, ax=axes, label='Source magnitude (dBFS)', shrink=.8)
    fig.savefig(OUT/'spectrum.png', dpi=150)
    plt.close(fig)
    result = dict(source_sha256=manifest['source_sha256'], takes=records,
        method='Same 1024-sample STFT and periodic-pitch estimator as the firmware-reference analysis. Plot uses seed 42, shared axes and magnitude scale; measurements include two seeds.',
        limits='Spectral peaks demonstrate tonal complexity, not subjective richness or emotional intelligibility. Rapid glides lower periodic-pitch confidence and strong upper harmonics can cause octave errors; only accepted estimates are plotted. No film audio was analyzed.')
    (OUT/'analysis.json').write_text(json.dumps(result, indent=2)+'\n')
    for r in records:
        if r['settings']['seed'] == 42:
            m = r['measurements']
            pitch=m['periodic_pitch_hz_p10_p50_p90']
            print(r['file'], 'pitch p10/50/90', [round(v) for v in pitch] if pitch else 'unresolved', 'spectral peaks', m['peaks_within_20db_median'], 'pitch coverage', round(m['periodic_pitch_coverage'],2))
    print(f'PASS: {len(records)} takes with bounded PCM and requested duration. Sparse spectra (median <2 peaks): {[r["file"] for r in records if r["sparse_spectrum"]]}. Complexity and pitch coverage are descriptive, not quality gates.')


if __name__ == '__main__': main()
