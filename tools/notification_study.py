#!/usr/bin/env python3
"""Build a short Poppy notification audition; optionally serve on localhost:8766."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import wave
from array import array
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'output/notification-study'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--serve', action='store_true')
    parser.add_argument('--port', type=int, default=8766)
    args = parser.parse_args()
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    subprocess.run([cargo, 'run', '--release', '--example', 'notification_study'], cwd=ROOT, check=True)
    subprocess.run([cargo, 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True)
    for cue in ['touch-down', 'touch-click']:
        subprocess.run([str(ROOT/'target/release/r2d2'), 'cue', cue, str(OUT/f'{cue}.wav')], check=True)
    files = {}
    for path in sorted(OUT.glob('*.wav')):
        with wave.open(str(path)) as wav:
            assert wav.getnchannels() == 1 and wav.getsampwidth() == 2
            samples = array('h', wav.readframes(wav.getnframes()))
            peak = max(abs(v) for v in samples)
            assert 0 < peak < 32767
            assert samples[0] == samples[-1] == 0
            files[path.name] = dict(duration_ms=round(1000*len(samples)/wav.getframerate()),
                                   peak=round(peak/32768, 4),
                                   rms=round((sum(v*v for v in samples)/len(samples))**0.5/32768, 5),
                                   sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    source_paths = [*sorted((ROOT/'src').rglob('*.rs')), ROOT/'examples/notification_study.rs', ROOT/'build.rs']
    manifest = dict(files=files, preview_gain=0.35, seed=1,
                    sources={str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in source_paths})
    (OUT/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    shutil.copy2(ROOT/'web/notifications.html', OUT/'index.html')
    for name, info in files.items():
        print(f'{name}: {info["duration_ms"]} ms, peak {info["peak"]}')
    if args.serve:
        handler = partial(SimpleHTTPRequestHandler, directory=str(OUT))
        with ThreadingHTTPServer(('127.0.0.1', args.port), handler) as server:
            print(f'Poppy notification study: http://127.0.0.1:{args.port}', flush=True)
            try:
                server.serve_forever()
            except KeyboardInterrupt:
                pass


if __name__ == '__main__':
    main()
