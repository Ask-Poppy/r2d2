#!/usr/bin/env python3
"""Inspect mono s16le references without third-party packages; never edit sources."""
import argparse
import array
import cmath
import hashlib
import json
import math
from pathlib import Path
import sys
import wave


def fft(values):
    n = len(values)
    j = 0
    for i in range(1, n):
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            values[i], values[j] = values[j], values[i]
    size = 2
    while size <= n:
        root = cmath.exp(-2j * math.pi / size)
        for start in range(0, n, size):
            w = 1
            for i in range(size // 2):
                a, b = values[start+i], w * values[start+i+size//2]
                values[start+i], values[start+i+size//2] = a+b, a-b
                w *= root
        size *= 2
    return values


def inspect(path, out, rate=44100):
    raw = path.read_bytes()
    if not raw or len(raw) % 2:
        raise ValueError(f"{path}: expected nonempty signed 16-bit PCM")
    pcm = array.array('h', raw)
    if sys.byteorder != 'little':
        pcm.byteswap()
    x = [v / 32768 for v in pcm]
    peak = max(map(abs, x))
    rms = math.sqrt(sum(v*v for v in x)/len(x))
    window_size = 2048
    window = [0.5-0.5*math.cos(2*math.pi*i/(window_size-1)) for i in range(window_size)]
    frames = []
    for offset in range(0, len(x), 441):
        frame = x[offset:offset+window_size]
        frame += [0.] * (window_size-len(frame))
        energy = math.sqrt(sum(v*v for v in frame)/window_size)
        if energy < max(0.003, rms * 0.12):
            continue
        spectrum = fft([complex(a*b) for a, b in zip(frame, window)])
        power = [abs(v)**2 for v in spectrum[:window_size//2+1]]
        total = sum(power[1:]) or 1
        dominant = max(range(1, len(power)), key=lambda i: power[i]) * rate/window_size
        centroid = sum(i*rate/window_size*p for i, p in enumerate(power))/total
        frames.append({'time_s': round(offset/rate, 3), 'dominant_hz': round(dominant),
                       'centroid_hz': round(centroid), 'rms': round(energy, 5),
                       'below_600_fraction': sum(power[:math.ceil(600*window_size/rate)])/total})
    # Match the firmware's SFX scalar at volume 100, without per-clip normalization.
    preview = array.array('h', (int(v*0.35) for v in pcm))
    if sys.byteorder != 'little':
        preview.byteswap()
    with wave.open(str(out / (path.stem+'.wav')), 'wb') as wav:
        wav.setparams((1, 2, rate, 0, 'NONE', 'not compressed'))
        wav.writeframes(preview.tobytes())
    pitches = sorted(f['dominant_hz'] for f in frames)
    result = {'name': path.stem, 'source': str(path.resolve()), 'sha256': hashlib.sha256(raw).hexdigest(),
              'bytes': len(raw), 'duration_s': round(len(x)/rate, 4), 'peak': round(peak, 4),
              'rms_dbfs': round(20*math.log10(max(rms, 1e-12)), 2),
              'dominant_hz_p10_p50_p90': [pitches[int((len(pitches)-1)*q)] for q in (.1, .5, .9)] if pitches else [],
              'active_frames': frames}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', nargs='?', type=Path, default=Path('../device/firmware/assets'))
    parser.add_argument('--out', type=Path, default=Path('output/references'))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    paths = sorted(args.source.glob('*.pcm'))
    if not paths:
        parser.error(f'no PCM files in {args.source}')
    results = [inspect(path, args.out) for path in paths]
    (args.out / 'analysis.json').write_text(json.dumps(results, indent=2)+'\n')
    for r in results:
        print(f"{r['name']:16} {r['duration_s']:5.3f}s  {r['rms_dbfs']:6.2f} dBFS  dominant p10/50/90 {r['dominant_hz_p10_p50_p90']}")


if __name__ == '__main__':
    main()
