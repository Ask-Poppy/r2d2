#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6"]
# ///
"""Verify measured reference targets and a matrix of rendered character takes.
Run after `cargo run --release -- demo` and the analysis script.
These checks validate selected acoustic properties, not subjective likeness.
"""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import wave
import numpy as np

ROOT = Path(__file__).resolve().parents[1]


def pcm(path):
    with wave.open(str(path)) as w:
        assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (1, 2, 44100)
        return np.frombuffer(w.readframes(w.getnframes()), dtype='<i2').astype(float)


def band_fraction(x, low, high):
    spectrum = abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2
    frequencies = np.fft.rfftfreq(len(x), 1 / 44100)
    return float(spectrum[(frequencies >= low) & (frequencies < high)].sum() / spectrum.sum())


def main():
    after = json.loads((ROOT / 'output/analysis-after/measurements.json').read_text())
    before = json.loads((ROOT / 'output/before-reference-fit/analysis/measurements.json').read_text())
    checks = []
    for name, pair in after.items():
        for label, row in pair.items():
            path = Path(row['source_path'])
            assert hashlib.sha256(path.read_bytes()).hexdigest() == row['sha256'], f'Stale analysis: {path}'
        ref, new, old = pair['reference'], pair['procedural'], before[name]['procedural']
        error = lambda s: abs(np.log2(s['centroid_hz_median'] / ref['centroid_hz_median']))
        if name in ('startup_yawn', 'startup_shaken'):
            assert error(new) < error(old), (name, 'voice frequency balance has not improved')
        # For clicks, timing and the within-packet sweep are the useful targets.
        # The old stationary ring already had a close average frequency.
        archived = ROOT / 'output/before-reference-fit' / Path(old['source_path']).name
        assert hashlib.sha256(archived.read_bytes()).hexdigest() == old['sha256']
        # Awake/ready were explicitly redesigned; report their comparison without
        # imposing the old recording's timing on a new utterance.
        if name not in ('startup_awake', 'ready'):
            assert abs(new['energy_time_s']['p95'] - ref['energy_time_s']['p95']) < .2
        checks.append(dict(sound=name, centroid_reference=ref['centroid_hz_median'],
                           centroid_before=old['centroid_hz_median'], centroid_after=new['centroid_hz_median'],
                           energy_p95_reference=ref['energy_time_s']['p95'], energy_p95_after=new['energy_time_s']['p95']))
    for name, tolerance_ms in [('touch_click', .6), ('touch_down', 2.)]:
        pair = after[name]
        assert abs(pair['reference']['rms_dbfs'] - pair['procedural']['rms_dbfs']) < .1
        assert abs(pair['reference']['rms_peak_time_ms'] - pair['procedural']['rms_peak_time_ms']) < tolerance_ms
        for ref, current in zip(pair['reference']['short_frequency_windows'][:3], pair['procedural']['short_frequency_windows'][:3]):
            assert abs(current['frequency_hz_p10_p50_p90'][1] / ref['frequency_hz_p10_p50_p90'][1] - 1) < .15
    pulse_rates = []
    yawn = after['startup_yawn']
    for target in yawn['reference']['pulse_rate_sensitivity']:
        if target['threshold_fraction'] != .15: continue
        candidates = [r for r in yawn['procedural']['pulse_rate_sensitivity']
                      if r['threshold_fraction'] == .15 and r['window_s'] == target['window_s']]
        assert len(candidates) == 1
        actual = candidates[0]['median_rate_hz']
        assert abs(actual / target['median_rate_hz'] - 1) < .12
        pulse_rates.append(dict(window_s=target['window_s'], reference=target['median_rate_hz'], procedural=actual))
    for mood in ['yawn', 'awake', 'shaken', 'sad', 'bored', 'touch-down', 'touch-click']:
        assert (ROOT / f'output/{mood}.wav').read_bytes() == (ROOT / f'output/before-performer/{mood}.wav').read_bytes()
    a = pcm(ROOT / 'output/accepted-core/yawn.wav')
    b = pcm(ROOT / 'output/yawn.wav')
    assert len(a) == len(b), 'clarity must not change duration'
    stop = round(.8 * 44100)
    presence_before, presence_after = [band_fraction(x[:stop], 600, 2000) for x in [a,b]]
    assert presence_after > presence_before * 1.15, 'upper partials should add measurable presence'
    binary = ROOT / 'target/release/r2d2'
    moods = subprocess.check_output([str(binary), 'list'], text=True).splitlines()
    # Preserve the actual accepted performers over multiple seeds, not just take 1.
    snapshot = ROOT / 'output/before-performer'
    anchor_hashes = json.loads((snapshot / 'manifest.json').read_text())['anchor_takes']
    with tempfile.TemporaryDirectory(prefix='poppy-anchors-') as directory:
        for name, digest in anchor_hashes.items():
            mood, tail = name.split('-seed')
            seed = tail.removesuffix('.wav')
            file = Path(directory) / name
            subprocess.run([str(binary), 'say', mood, str(file), '--seed', seed], check=True, capture_output=True)
            assert hashlib.sha256(file.read_bytes()).hexdigest() == digest, name
    takes = []
    with tempfile.TemporaryDirectory(prefix='poppy-verify-') as directory:
        output = Path(directory) / 'take.wav'
        for mood in moods:
            for intensity in [0., .5, 1.]:
                hashes = set()
                for seed in [0, 1, 42, 1901, 4294967295]:
                    subprocess.run([str(binary), 'say', mood, str(output), '--intensity', str(intensity), '--seed', str(seed)], check=True, capture_output=True)
                    x = pcm(output)
                    peak = float(np.max(abs(x)))
                    assert 0 < peak < 27300 * .35
                    assert x[0] == x[-1] == 0
                    assert .2 < len(x) / 44100 < 4.5
                    digest = hashlib.sha256(output.read_bytes()).hexdigest()
                    assert digest not in hashes, (mood, intensity, seed, 'repeated take')
                    hashes.add(digest)
                    takes.append(dict(expression=mood, intensity=intensity, seed=seed, samples=len(x), peak_preview=peak/32768, sha256=digest))
    result = dict(acoustic_checks=checks, yawn_pulse_rates=pulse_rates,
                  early_yawn_energy_fraction_600_2000_hz=dict(before=presence_before, after=presence_after),
                  unchanged_core=['yawn','awake','shaken','sad','bored'], unchanged_touch=['touch-down','touch-click'], anchor_seed_checks=anchor_hashes, redesigned_reference_voices=['ready'], matrix=takes,
                  limits='Default reference checks and a multi-seed delivery matrix; not a listening study, target timing test or physical speaker acceptance.')
    (ROOT / 'output/verification.json').write_text(json.dumps(result, indent=2) + '\n')
    print(f'PASS: six reference comparisons, yawn pulse rates/presence, five preserved favourites across five seeds and both unchanged cues, {len(takes)} character takes.')
    print(f'Early yawn energy in 600–2000 Hz: {presence_before:.2%} → {presence_after:.2%}')


if __name__ == '__main__': main()
