#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Inspect the three controlled candidates without equating a metric with preference."""
import hashlib
import json
from pathlib import Path
import wave
import numpy as np
from analyze_audio import analyze, db
import matplotlib.pyplot as plt

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/performer-trials'


def main():
    manifest = json.loads((OUT/'manifest.json').read_text())
    for name, digest in manifest['source_sha256'].items():
        assert hashlib.sha256((ROOT/name).read_bytes()).hexdigest() == digest
    moods = manifest['rebuilt']
    fig, axes = plt.subplots(len(moods), 3, figsize=(14, 18), constrained_layout=True, sharex=True, sharey=True)
    records = []
    for take in manifest['takes']:
        if take['seed'] != 1: continue
        file = OUT/take['matched_file']
        assert hashlib.sha256(file.read_bytes()).hexdigest() == take['matched_sha256']
        with wave.open(str(file)) as w:
            x = np.frombuffer(w.readframes(w.getnframes()), dtype='<i2').astype(float)/32768
        summary, data = analyze(x)
        records.append(dict(mood=take['mood'], variant=take['variant'], file=take['matched_file'], measurements=summary))
        row = moods.index(take['mood'])
        col = ['previous','tone','rebuilt'].index(take['variant'])
        ax = axes[row,col]
        mesh = ax.pcolormesh(data['st'], data['f'], db(abs(data['z'])), shading='auto', cmap='magma', vmin=-80, vmax=-25, rasterized=True)
        ax.set(xlim=(0,2.), ylim=(75,5000), yscale='log')
        ax.set_yticks([100,300,1000,3000], labels=['100','300','1k','3k'])
        if row == 0: ax.set_title(['Previous','Tone change only','Rebuilt'][col])
        if col == 0: ax.set_ylabel(take['mood'].title()+'\nFrequency (Hz)')
        if row == len(moods)-1: ax.set_xlabel('Time (seconds)')
    fig.suptitle('Seven Poppy voices · controlled comparison, seed 1\nActive RMS matched; common axes and magnitude scale',fontsize=16)
    fig.colorbar(mesh, ax=axes, label='Preview magnitude (dBFS)', shrink=.5)
    fig.savefig(OUT/'comparison.png',dpi=125)
    plt.close(fig)
    result = dict(source_sha256=manifest['source_sha256'],takes=records,
        limits='21 seed-1 comparisons. Same analysis as firmware references. Spectrum and control-shape evidence only; neither emotional recognition nor subjective aliveness is established. Level matching uses gated RMS, not perceptual loudness. Pitch estimates can have octave errors.')
    (OUT/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    for r in records:
        if r['variant']=='rebuilt':
            m=r['measurements'];print(r['mood'],'centroid',round(m['centroid_hz_median']),'peaks',m['peaks_within_20db_median'])
    print(OUT/'comparison.png')


if __name__ == '__main__': main()
