#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Goal metrics. 1, pitch motion: how much of the voiced time the pitch sits flat.
Voiced YIN frames (analyze_audio.periodic_pitch, 5 ms hop), split into continuous
runs at gaps or octave-sized jumps (tracker harmonic errors), smoothed over 160 ms (one vibrato period).
'flat' = share of frames whose slope is under 150 cents/s; 'speed' = median
|slope| in cents/s.
2, pulse bite: in 10 ms frames of the active sound, the 3-8 kHz band relative to
200-2000 Hz; how far its brightest moments (95th pct) exceed the median, in dB.
3, texture: in voiced loud frames, the share of 300-6000 Hz energy lying between
the harmonic lines (not within 3% + 25 Hz of one); 0 = perfectly clean lines.
Run: uv run tools/alive_metrics.py FILE.wav ...
"""
import sys
import wave
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from analyze_audio import periodic_pitch  # noqa: E402
from scipy import signal  # noqa: E402


def read(path):
    with wave.open(str(path)) as w:
        assert w.getframerate() == 44100 and w.getsampwidth() == 2, path
        x = np.frombuffer(w.readframes(w.getnframes()), '<i2').astype(float)
        return x.reshape(-1, w.getnchannels()).mean(1) / 32768


def motion(path):
    t = periodic_pitch(read(path))
    voiced = (t[:, 2] > 0.6) & (t[:, 3] > 0.1 * t[:, 3].max()) & np.isfinite(t[:, 1])
    slopes = []
    run = []
    for i in range(len(t) + 1):
        cents = 1200 * np.log2(t[i, 1]) if i < len(t) and voiced[i] else None
        if cents is not None and run and abs(cents - run[-1]) < 600:
            run.append(cents)
            continue
        if len(run) >= 40:  # at least 200 ms
            # 160 ms: one vibrato period, so this sees contour bends, not wobble.
            smooth = np.convolve(run, np.ones(32) / 32, mode="valid")
            slopes.extend(np.abs(np.diff(smooth)) / 0.005)
        run = [cents] if cents is not None else []
    if len(slopes) < 20:
        return None
    slopes = np.array(slopes)
    return dict(flat=float(np.mean(slopes < 150)), speed=float(np.median(slopes)), frames=len(slopes))


def bite(x):
    band = lambda lo, hi: signal.sosfilt(signal.butter(4, [lo, hi], 'bandpass', fs=44100, output='sos'), x)
    frames = len(x) // 441
    energy = lambda v: (v[:frames * 441].reshape(frames, 441) ** 2).mean(1)
    low, high = energy(band(200, 2000)), energy(band(3000, 8000))
    # Within 10 dB of the peak: quiet tails are breath noise, not pulses.
    active = energy(x) > 0.1 * energy(x).max()
    # Brightness relative to the body, so overall loudness swings cancel out.
    tilt = 10 * np.log10((high[active] + 1e-12) / (low[active] + 1e-12))
    return float(np.percentile(tilt, 95) - np.median(tilt))


def texture(path):
    x = read(path)
    t = periodic_pitch(x)
    shares = []
    window = np.hanning(2048)
    freqs = np.fft.rfftfreq(2048, 1 / 44100)
    band = (freqs > 300) & (freqs < 6000)
    for time, f0, conf, rms in t[(t[:, 2] > 0.6) & (t[:, 3] > 0.1 * t[:, 3].max())]:
        start = int(time * 44100) - 1024
        if start < 0 or start + 2048 > len(x):
            continue
        power = np.abs(np.fft.rfft(x[start:start + 2048] * window)) ** 2
        # Tracker may report an octave up; f0/2's grid also covers f0's lines.
        best = 0.
        for base in (f0, f0 / 2):
            near = np.abs(freqs / base - np.round(freqs / base)) * base < 0.03 * base + 25
            best = max(best, power[band & near].sum() / power[band].sum())
        shares.append(1 - best)
    return float(np.median(shares)) if shares else float('nan')


if __name__ == '__main__':
    for path in sys.argv[1:]:
        m = motion(path)
        pitch = ' ' * 30 if m is None else f'flat {m["flat"]:4.0%}  speed {m["speed"]:5.0f} c/s  '
        print(f'{Path(path).stem:20} {pitch}bite {bite(read(path)):5.1f} dB  texture {texture(path):.2f}')
