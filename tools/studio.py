#!/usr/bin/env python3
"""Local Poppy Sound Studio. Runs the real Rust renderer; Python stdlib only."""
import argparse
import base64
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / 'target/release/r2d2'
CHARACTER = ROOT / 'poppy.character'
CUES_FILE = ROOT / 'poppy.cues'
EVENTS = (
    'wake', 'touched', 'shaken', 'head-shake', 'charging', 'listening',
    'thinking', 'reply', 'error', 'success', 'alert', 'idle', 'sleep',
)
ACTS = (
    'hello', 'acknowledge', 'listening', 'working', 'curious',
    'got-it', 'oops', 'alert', 'goodbye', 'head-shake', 'charge',
)


def parse_cues_file():
    text = CUES_FILE.read_text() if CUES_FILE.is_file() else ''
    items = []
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith('#') or ':' not in s:
            continue
        name, spec = s.split(':', 1)
        items.append(dict(name=name.strip(), spec=' '.join(spec.split())))
    return items


def run_r2d2(*args):
    done = subprocess.run([str(BINARY), *args], capture_output=True, text=True, timeout=20)
    if done.returncode:
        msg = done.stderr.strip().removeprefix('Error: ').removeprefix('"').removesuffix('"').replace('\\"', '"')
        raise ValueError(msg or 'Renderer error')
    return done.stdout


class Handler(BaseHTTPRequestHandler):
    def check_origin(self):
        allowed = {f'http://127.0.0.1:{self.server.server_port}', f'http://localhost:{self.server.server_port}', None}
        if self.headers.get('Origin') not in allowed:
            self.fail(403, 'Use the local studio page')
            return False
        return True

    def send(self, status, content_type, body, filename=None):
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'no-store')
        self.send_header('X-Content-Type-Options', 'nosniff')
        if filename:
            self.send_header('Content-Disposition', f'attachment; filename="{filename}"')
        self.end_headers()
        self.wfile.write(body)

    def fail(self, status, message):
        self.send(status, 'application/json', json.dumps({'error': message}).encode())

    def do_GET(self):
        path = self.path.split('?', 1)[0]
        if path == '/api/character':
            text = CHARACTER.read_text() if CHARACTER.is_file() else ''
            counts = {e: 0 for e in EVENTS}
            for line in text.splitlines():
                s = line.strip()
                if s and not s.startswith('#') and ':' in s:
                    ev = s.split(':', 1)[0].strip()
                    if ev in counts:
                        counts[ev] += 1
            return self.send(200, 'application/json', json.dumps(dict(events=list(EVENTS), counts=counts)).encode())

        if path == '/api/cues-bank':
            return self.send(200, 'application/json', json.dumps(dict(cues=parse_cues_file())).encode())

        static = {
            '/': ('index.html', 'text/html; charset=utf-8'),
            '/cues': ('cues.html', 'text/html; charset=utf-8'),
            '/hum': ('hum.html', 'text/html; charset=utf-8'),
            '/style.css': ('style.css', 'text/css; charset=utf-8'),
            '/stage.js': ('stage.js', 'application/javascript; charset=utf-8'),
        }
        if path in static:
            file, mime = static[path]
            return self.send(200, mime, (ROOT / 'web' / file).read_bytes())

        if path in ('/audition', '/audition/'):
            self.send_response(302)
            self.send_header('Location', '/')
            self.end_headers()
            return

        if path in ('/candidates', '/candidates/'):
            file = ROOT / 'output/candidates/index.html'
            if file.is_file():
                return self.send(200, 'text/html; charset=utf-8',
                                 file.read_bytes().replace(b"src='", b"src='/candidates/").replace(b'src="', b'src="/candidates/'))
        if path.startswith('/candidates/'):
            name = path[len('/candidates/'):]
            if name.endswith('.wav') and '/' not in name and '\\' not in name:
                file = ROOT / 'output/candidates' / name
                if file.is_file():
                    return self.send(200, 'audio/wav', file.read_bytes())

        self.fail(404, 'Not found')

    def handle_hum(self):
        if not self.check_origin():
            return
        if self.headers.get('Content-Type', '').split(';')[0] != 'audio/wav':
            return self.fail(415, 'Expected audio/wav')
        try:
            size = int(self.headers.get('Content-Length', '0'))
            if not 44 < size <= 2_000_000:
                raise ValueError('Recording must be under about 8 seconds')
            query = urllib.parse.parse_qs(self.path.partition('?')[2])
            register = float(query.get('register', [1.0])[0])
            range_ = float(query.get('range', [1.6])[0])
            seed = int(query.get('seed', ['3'])[0])
            if not (0.75 <= register <= 1.25 and 0.5 <= range_ <= 3 and 0 <= seed <= 0xffffffff):
                raise ValueError('Invalid register, range, or seed')
            with tempfile.TemporaryDirectory(prefix='poppy-hum-') as folder:
                folder = Path(folder)
                (folder / 'in.wav').write_bytes(self.rfile.read(size))
                out_stats = run_r2d2(
                    'hum', str(folder / 'in.wav'), str(folder / 'out.wav'),
                    '--keys', str(folder / 'keys.json'),
                    '--register', str(register), '--range', str(range_),
                    '--seed', '1', '--rate', '48000',
                )
                variations = []
                base = seed if seed > 1 else 3
                for offset in (0, 8, 26):
                    vseed = (base + offset) | 2
                    vout = folder / f'var-{vseed}.wav'
                    run_r2d2(
                        'hum', str(folder / 'in.wav'), str(vout),
                        '--register', str(register), '--range', str(range_),
                        '--seed', str(vseed), '--rate', '48000',
                    )
                    variations.append(dict(seed=vseed, wav=base64.b64encode(vout.read_bytes()).decode()))
                body = dict(
                    wav=base64.b64encode((folder / 'out.wav').read_bytes()).decode(),
                    variations=variations,
                    keys=(folder / 'keys.json').read_text(),
                    stats=' '.join(out_stats.split()[1:]),
                )
            return self.send(200, 'application/json', json.dumps(body).encode())
        except (ValueError, subprocess.TimeoutExpired) as error:
            return self.fail(400, str(error))

    def handle_capture(self):
        if not self.check_origin():
            return
        if self.headers.get('Content-Type', '').split(';')[0] != 'audio/wav':
            return self.fail(415, 'Expected audio/wav')
        try:
            size = int(self.headers.get('Content-Length', '0'))
            if not 44 < size <= 2_000_000:
                raise ValueError('Recording must be under about 4 seconds')
            query = urllib.parse.parse_qs(self.path.partition('?')[2])
            register = float(query.get('register', [1.0])[0])
            range_ = float(query.get('range', [1.5])[0])
            seed = int(query.get('seed', ['2'])[0])
            if not (0.75 <= register <= 1.25 and 0.5 <= range_ <= 3 and 0 <= seed <= 0xffffffff):
                raise ValueError('Invalid register, range, or seed')
            with tempfile.TemporaryDirectory(prefix='poppy-capture-') as folder:
                folder = Path(folder)
                (folder / 'in.wav').write_bytes(self.rfile.read(size))
                out_stats = run_r2d2(
                    'capture', str(folder / 'in.wav'), str(folder / 'out.wav'),
                    '--spec', str(folder / 'spec.json'),
                    '--register', str(register), '--range', str(range_),
                    '--seed', str(seed), '--rate', '48000',
                )
                meta = json.loads((folder / 'spec.json').read_text())
                body = dict(
                    wav=base64.b64encode((folder / 'out.wav').read_bytes()).decode(),
                    spec=meta['spec'],
                    gain=meta['gain'],
                    knots=meta['knots'],
                    stats=' '.join(out_stats.split()[1:]),
                )
            return self.send(200, 'application/json', json.dumps(body).encode())
        except (ValueError, subprocess.TimeoutExpired) as error:
            return self.fail(400, str(error))

    def do_POST(self):
        path = self.path.split('?', 1)[0]
        if path == '/api/hum':
            return self.handle_hum()
        if path == '/api/capture':
            return self.handle_capture()
        if path not in (
            '/api/gen', '/api/render', '/api/cue', '/api/patch',
            '/api/cues-bank', '/api/scene', '/api/scene-sync',
            '/api/character', '/api/character-clear',
        ):
            return self.fail(404, 'Not found')
        if not self.check_origin():
            return
        if self.headers.get('Content-Type', '').split(';')[0] != 'application/json':
            return self.fail(415, 'Expected application/json')
        try:
            size = int(self.headers.get('Content-Length', '0'))
            if not 0 < size <= 8192:
                raise ValueError('Invalid request size')
            data = json.loads(self.rfile.read(size))
            if not isinstance(data, dict):
                raise ValueError('Expected JSON object')

            if path == '/api/gen':
                act = data.get('act')
                energy = float(data.get('energy', 0.5))
                duration = float(data.get('duration', 0.0))
                seed = int(data.get('seed', 1))
                if (
                    act not in ACTS
                    or not (0 <= energy <= 1)
                    or not (duration == 0 or 200 <= duration <= 3500)
                    or not (0 <= seed <= 0xffffffff)
                ):
                    raise ValueError('Invalid act, energy, duration, or seed')
                with tempfile.TemporaryDirectory(prefix='poppy-gen-') as folder:
                    wav = Path(folder) / 'gen.wav'
                    extra = ['--duration', str(duration)] if duration >= 200 else []
                    run_r2d2('gen', str(wav), '--act', act, '--energy', str(energy), '--seed', str(seed), '--rate', '48000', *extra)
                    return self.send(200, 'audio/wav', wav.read_bytes(), f'poppy-{act}-s{seed}.wav')

            if path == '/api/render':
                mood = data.get('mood')
                seed = int(data.get('seed', 1))
                if mood not in self.server.moods or not (0 <= seed <= 0xffffffff):
                    raise ValueError('Invalid mood or seed')
                with tempfile.TemporaryDirectory(prefix='poppy-mood-') as folder:
                    wav = Path(folder) / 'mood.wav'
                    run_r2d2('render', mood, str(wav), '--seed', str(seed), '--rate', '48000')
                    return self.send(200, 'audio/wav', wav.read_bytes(), f'poppy-{mood}-s{seed}.wav')

            if path == '/api/cue':
                mood = data.get('mood')
                seed = int(data.get('seed', 1))
                pitch = float(data.get('pitch', 1.0))
                gain = float(data.get('gain', 1.0))
                if mood not in self.server.cues or not (0.5 <= pitch <= 2) or not (0 <= gain <= 1):
                    raise ValueError('Invalid cue settings')
                with tempfile.TemporaryDirectory(prefix='poppy-cue-') as folder:
                    wav = Path(folder) / 'cue.wav'
                    run_r2d2('cue', mood, str(wav), '--pitch', str(pitch), '--gain', str(gain), '--seed', str(seed), '--rate', '48000')
                    return self.send(200, 'audio/wav', wav.read_bytes(), f'poppy-{mood}.wav')

            if path == '/api/patch':
                target = str(data.get('spec') or data.get('name') or '').strip()
                if not target or len(target) > 240:
                    raise ValueError('Provide a cue name or patch spec')
                seed = int(data.get('seed', 2))
                semitones = int(data.get('semitones', 0))
                focus = bool(data.get('focus', False))
                anticipate = bool(data.get('anticipate', False))
                if not (0 <= seed <= 0xffffffff) or not (-12 <= semitones <= 12):
                    raise ValueError('Invalid seed or semitones')
                args = ['--seed', str(seed), '--semitones', str(semitones), '--rate', '48000']
                if 'material' in data and data['material'] is not None:
                    mat = float(data['material'])
                    if not (0 <= mat <= 1):
                        raise ValueError('Invalid material')
                    args += ['--material', str(mat)]
                if 'bounce' in data and data['bounce'] is not None:
                    bnc = float(data['bounce'])
                    if not (0 <= bnc <= 1):
                        raise ValueError('Invalid bounce')
                    args += ['--bounce', str(bnc)]
                if focus:
                    args.append('--focus')
                if anticipate:
                    args.append('--anticipate')
                if CUES_FILE.is_file():
                    args += ['--cues', str(CUES_FILE)]
                with tempfile.TemporaryDirectory(prefix='poppy-patch-') as folder:
                    wav = Path(folder) / 'patch.wav'
                    sync = Path(folder) / 'sync.json'
                    run_r2d2('patch', target, str(wav), '--sync', str(sync), *args)
                    if data.get('format') == 'wav':
                        return self.send(200, 'audio/wav', wav.read_bytes(), 'poppy-cue.wav')
                    payload = dict(
                        wav=base64.b64encode(wav.read_bytes()).decode(),
                        sync=json.loads(sync.read_text()) if sync.is_file() else [],
                    )
                    return self.send(200, 'application/json', json.dumps(payload).encode())

            if path == '/api/cues-bank':
                name = str(data.get('name', '')).strip().lower()
                spec = ' '.join(str(data.get('spec', '')).split())
                if not name or not all(c.isalnum() or c == '-' for c in name) or len(name) > 32:
                    raise ValueError('Cue name must be lowercase letters, digits, or hyphens')
                with tempfile.TemporaryDirectory(prefix='poppy-cuebank-') as folder:
                    check_wav = Path(folder) / 'check.wav'
                    run_r2d2('patch', spec, str(check_wav), '--rate', '48000')
                    before = CUES_FILE.read_text() if CUES_FILE.is_file() else ''
                    lines = []
                    replaced = False
                    for l in before.splitlines():
                        st = l.strip()
                        if st and not st.startswith('#') and ':' in st and st.split(':', 1)[0].strip() == name:
                            lines.append(f'{name}: {spec}')
                            replaced = True
                        else:
                            lines.append(l)
                    if not replaced:
                        lines.append(f'{name}: {spec}')
                    after = '\n'.join(lines).rstrip() + '\n'
                    candidate = Path(folder) / 'poppy.cues'
                    candidate.write_text(after)
                    run_r2d2('patch', name, str(check_wav), '--cues', str(candidate), '--rate', '48000')
                    CUES_FILE.write_text(after)
                return self.send(200, 'application/json', json.dumps(dict(name=name, cues=parse_cues_file())).encode())

            if path in ('/api/scene', '/api/scene-sync'):
                script = data.get('script')
                seed = int(data.get('seed', 7))
                focus = bool(data.get('focus', False))
                if not isinstance(script, str) or not (0 <= seed <= 0xffffffff):
                    raise ValueError('Send a script and integer seed')
                with tempfile.TemporaryDirectory(prefix='poppy-scene-') as folder:
                    wav = Path(folder) / 'scene.wav'
                    sync = Path(folder) / 'sync.json'
                    extra = []
                    if CHARACTER.is_file():
                        extra += ['--sounds', str(CHARACTER)]
                    if CUES_FILE.is_file():
                        extra += ['--cues', str(CUES_FILE)]
                    if focus:
                        extra.append('--focus')
                    run_r2d2('scene', str(wav), script, '--seed', str(seed), '--rate', '48000', '--sync', str(sync), *extra)
                    if path == '/api/scene-sync':
                        payload = dict(
                            wav=base64.b64encode(wav.read_bytes()).decode(),
                            sync=json.loads(sync.read_text()) if sync.is_file() else [],
                        )
                        return self.send(200, 'application/json', json.dumps(payload).encode())
                    return self.send(200, 'audio/wav', wav.read_bytes(), f'poppy-scene-s{seed}.wav')

            if path == '/api/character-clear':
                ev = data.get('event')
                if ev not in EVENTS:
                    raise ValueError('Unknown event')
                before = CHARACTER.read_text() if CHARACTER.is_file() else ''
                kept = [l for l in before.splitlines() if l.split(':', 1)[0].strip() != ev]
                CHARACTER.write_text('\n'.join(kept) + ('\n' if kept else ''))
                return self.send(200, 'application/json', json.dumps(dict(event=ev, takes=0)).encode())

            if path == '/api/character':
                ev = data.get('event')
                keys = data.get('keys')
                if ev not in EVENTS or not isinstance(keys, list) or not (2 <= len(keys) <= 40) \
                        or not all(isinstance(k, dict) and set(k) == {'ms', 'hz', 'pressure'}
                                   and all(type(v) in (int, float) and math.isfinite(v) for v in k.values()) for k in keys):
                    raise ValueError('Send a valid event and keys from a hum')
                line = f"{ev}: " + ', '.join(f"{k['ms']:g} {k['hz']:g} {k['pressure']:g}" for k in keys)
                before = CHARACTER.read_text() if CHARACTER.is_file() else ''
                after = before + ('' if before.endswith('\n') or not before else '\n') + line + '\n'
                with tempfile.TemporaryDirectory(prefix='poppy-char-') as folder:
                    candidate = Path(folder) / 'poppy.character'
                    candidate.write_text(after)
                    run_r2d2('scene', str(Path(folder) / 'check.wav'), f'0 {ev}', '--sounds', str(candidate))
                CHARACTER.write_text(after)
                takes = sum(1 for l in after.splitlines() if l.split(':', 1)[0].strip() == ev)
                return self.send(200, 'application/json', json.dumps(dict(event=ev, takes=takes)).encode())
        except (ValueError, TypeError) as error:
            return self.fail(400, str(error))
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired, OSError):
            return self.fail(500, 'Renderer failed; check studio terminal.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8765)
    args = parser.parse_args()
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    subprocess.run([cargo, 'build', '--release', '--bin', 'r2d2'], cwd=ROOT, check=True)
    moods = subprocess.check_output([str(BINARY), 'list'], text=True).splitlines()
    cues = subprocess.check_output([str(BINARY), 'list-cues'], text=True).splitlines()
    with ThreadingHTTPServer(('127.0.0.1', args.port), Handler) as server:
        server.moods = moods
        server.cues = cues
        print(f'Poppy Sound Studio: http://127.0.0.1:{server.server_port} — Ctrl+C to stop', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == '__main__':
    main()
