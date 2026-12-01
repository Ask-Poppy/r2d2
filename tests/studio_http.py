#!/usr/bin/env python3
"""End-to-end check against a running `python3 tools/studio.py` on localhost."""
import io
import json
from pathlib import Path
import subprocess
import tempfile
from urllib.request import Request, urlopen
from urllib.error import HTTPError
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE = 'http://127.0.0.1:8765'


def request(path, data=None, expected=200):
    body = None if data is None else json.dumps(data).encode()
    req = Request(BASE + path, data=body, headers={'Content-Type': 'application/json'})
    try:
        response = urlopen(req, timeout=15)
    except HTTPError as error:
        response = error
    assert response.status == expected, (path, response.status, response.read())
    return response.read()


def validate_wav(data):
    with wave.open(io.BytesIO(data)) as wav:
        assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) == (1, 2, 44100)
        assert wav.getnframes() > 100
        assert len(wav.readframes(wav.getnframes())) == wav.getnframes() * 2


def main():
    presets = json.loads(request('/api/presets'))
    assert len(presets['moods']) == 12 and len(presets['cues']) == 2
    for path in ['/', '/studio.js', '/space.js', '/style.css']:
        assert request(path)
    assert b'id="space"' in request('/') and b'id="pads"' in request('/')
    assert b'First words.' in request('/speech')
    for text in ('hello', "I'm Poppy", 'ready', 'yes', 'no'):
        validate_wav(request('/api/speech', dict(text=text, pitch=1)))
    for invalid in [dict(text='unknown', pitch=1), dict(text='hello', pitch=True),
                    dict(text='hello', pitch=float('nan')), dict(text='hello', pitch=2),
                    dict(text='hello'), ['hello']]:
        request('/api/speech', invalid, 400)
    for path in ['/listen', '/listen/', '/listen.js', '/listen.css']:
        assert request(path)
    brand = json.loads(request('/listen/manifest.json'))
    assert len(brand['anchors']) == 5 and len(brand['comparisons']) == 7 and len(brand['scenes']) == 3
    for name in brand['files']:
        wav = request('/listen/' + name)
        validate_wav(wav)
        assert wav == (ROOT / 'output/brand-audition' / name).read_bytes()
    request('/listen/../Cargo.toml', expected=404)
    request('/listen/%2e%2e/Cargo.toml', expected=404)
    assert b'A thought in progress.' in request('/waiting')
    waiting = json.loads(request('/waiting/analysis.json'))
    for name in waiting['files']:
        wav = request('/waiting/' + name)
        validate_wav(wav)
        assert wav == (ROOT / 'output/waiting-study' / name).read_bytes()
    request('/waiting/../Cargo.toml', expected=404)
    assert request('/waiting/comparison.png').startswith(b'\x89PNG')
    custom = dict(pitch=0.9, speed=1.1, character=0.85, warble=1.8, gain=0.8, seed=42)
    rendered = {}
    for mood in presets['moods']:
        rendered[mood] = request('/api/render', dict(mood=mood, **custom))
        validate_wav(rendered[mood])
    assert request('/api/render', dict(mood='yawn', **custom)) == rendered['yawn']
    assert request('/api/render', dict(mood='yawn', **(custom | {'seed': 43}))) != rendered['yawn']
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / 'yawn.wav'
        args = [str(ROOT / 'target/release/r2d2'), 'render', 'yawn', str(output)]
        for key, value in custom.items():
            args.extend(['--' + key, str(value)])
        subprocess.run(args, check=True, capture_output=True)
        assert output.read_bytes() == rendered['yawn'], 'API must return the same Rust samples'
    with zipfile.ZipFile(io.BytesIO(request('/api/pack', custom))) as archive:
        assert len(archive.namelist()) == len(presets['moods']) + 2
        assert json.loads(archive.read('settings.json')) == custom
        for mood, wav in rendered.items():
            assert archive.read(f'{mood}-42.wav') == wav
    voice = dict(energy=.65, inflection=-.7, duration=1300., register=.9, warmth=.8, liveliness=.6, seed=71)
    voice_wav = request('/api/voice', voice)
    validate_wav(voice_wav)
    assert request('/api/voice', voice) == voice_wav
    assert request('/api/voice', voice | {'seed':72}) != voice_wav
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / 'free.wav'
        args = [str(ROOT / 'target/release/r2d2'), 'voice', str(output)]
        for key, value in voice.items(): args.extend(['--' + key, str(value)])
        subprocess.run(args, check=True, capture_output=True)
        assert output.read_bytes() == voice_wav
    for invalid in [dict(energy=2), dict(inflection=-2), dict(duration=299), dict(duration=True), dict(seed=1.5), dict(mood='yawn'), dict(pitch=1), dict(energy=float('nan'))]:
        request('/api/voice', invalid, 400)
    request('/api/voice', ['invalid'], 400)
    for mood in presets['before_minimal']:
        before = request('/before-minimal/' + mood)
        validate_wav(before)
        assert before == (ROOT / f'output/before-performer/{mood}.wav').read_bytes()
    request('/before-minimal/../Cargo.toml', expected=404)
    character = dict(intensity=0.7, register=0.95, warmth=0.8, liveliness=0.6, seed=52)
    takes = {}
    for mood in presets['moods']:
        takes[mood] = request('/api/say', dict(mood=mood, **character))
        validate_wav(takes[mood])
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / 'happy.wav'
        args = [str(ROOT / 'target/release/r2d2'), 'say', 'happy', str(output)]
        for key, value in character.items(): args.extend(['--' + key, str(value)])
        subprocess.run(args, check=True, capture_output=True)
        assert output.read_bytes() == takes['happy']
    with zipfile.ZipFile(io.BytesIO(request('/api/character-pack', character))) as archive:
        assert len(archive.namelist()) == len(presets['moods']) + 2
        assert json.loads(archive.read('settings.json')) == character
        for mood, wav in takes.items(): assert archive.read(f'{mood}-52.wav') == wav
    for mood in presets['moods']:
        assert request('/api/say', dict(mood=mood)) == request('/api/render', dict(mood=mood))
    assert b'One voice. Room to express.' in request('/range')
    assert b'Seven new performances.' in request('/trials')
    trials = json.loads(request('/trials/manifest.json'))
    assert len(trials['takes']) == 63
    for take in trials['takes']:
        for key in ['file','matched_file']:
            data = request('/trials/' + take[key])
            validate_wav(data)
            assert data == (ROOT / 'output/performer-trials' / take[key]).read_bytes()
    request('/trials/tone-source/Cargo.toml', expected=404)
    request('/trials/../Cargo.toml', expected=404)
    ranges = json.loads(request('/range/manifest.json'))
    assert len(ranges['takes']) == 18 and len(ranges['comparisons']) == 12
    for take in ranges['takes']: validate_wav(request('/range/' + take['file']))
    for item in ranges['comparisons']:
        for version in ('before','after'): validate_wav(request(f'/range/{item["mood"]}-{version}.wav'))
    request('/range/../Cargo.toml', expected=404)
    for path in ['/showcase', '/showcase/']:
        assert b'character scene' in request(path)
    manifest = json.loads(request('/showcase/manifest.json'))
    assert len(manifest['takes']) == 36
    for take in manifest['takes']:
        validate_wav(request('/showcase/' + take['file']))
    validate_wav(request('/showcase/scene.wav'))
    validate_wav(request('/core/yawn'))
    request('/showcase/../Cargo.toml', expected=404)
    for previous in presets['previous']: validate_wav(request('/previous/' + previous))
    request('/previous/../Cargo.toml', expected=404)
    for invalid in [dict(intensity=2), dict(warmth=True), dict(register=0.2), dict(pitch=1), dict(seed=3.5)]:
        request('/api/say', dict(mood='ready', **invalid), 400)
    for cue in presets['cues']:
        wav = request('/api/cue', dict(mood=cue, pitch=1., gain=1., seed=1))
        validate_wav(wav)
        assert wav != request('/api/cue', dict(mood=cue, pitch=0.75, gain=1., seed=1))
        request('/api/cue', dict(mood=cue, warble=1.), 400)
        request('/api/render', dict(mood=cue), 400)
    for reference in presets['references']:
        validate_wav(request('/reference/' + reference))
    for invalid in [dict(pitch=9), dict(warble='bad'), dict(seed=-1), dict(seed=True), dict(mood='missing')]:
        request('/api/render', invalid, 400)
    request('/api/render', ['invalid'], 400)
    print('PASS: free voice, direct and character APIs, twelve voices, two touch cues, references and previous takes, Rust parity, both ZIPs, invalid settings')


if __name__ == '__main__':
    main()
