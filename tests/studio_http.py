#!/usr/bin/env python3
"""End-to-end HTTP smoke test against a running `python3 tools/studio.py`."""
import base64
import io
import json
from urllib.error import HTTPError
from urllib.request import Request, urlopen
import wave

BASE = 'http://127.0.0.1:8765'


def request(path, data=None, expected=200):
    body = None if data is None else json.dumps(data).encode()
    headers = {'Origin': BASE}
    if body is not None:
        headers['Content-Type'] = 'application/json'
    req = Request(BASE + path, data=body, headers=headers)
    try:
        response = urlopen(req, timeout=15)
    except HTTPError as error:
        response = error
    assert response.status == expected, (path, response.status, response.read())
    return response.read()


def validate_wav(data):
    with wave.open(io.BytesIO(data)) as w:
        assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (1, 2, 48000)
        assert w.getnframes() > 200


def main():
    for path in ['/', '/cues', '/hum', '/style.css', '/stage.js']:
        body = request(path)
        assert body and b'/creature' not in body, path
    request('/creature', expected=404)

    char = json.loads(request('/api/character'))
    assert 'events' in char and 'counts' in char

    cues = json.loads(request('/api/cues-bank'))['cues']
    assert [c['name'] for c in cues] == [
        'step-done', 'hint-nudge', 'try-again', 'idea-chime', 'solved', 'focus-bell',
    ]

    for act in ('hello', 'acknowledge', 'working', 'got-it', 'oops'):
        validate_wav(request('/api/gen', dict(act=act, energy=0.5, duration=0, seed=7)))
    validate_wav(request('/api/gen', dict(act='hello', energy=0.75, duration=650, seed=11)))

    for cue in ('touch-click', 'touch-down', 'loading-tick', 'confirm', 'reset-warn'):
        validate_wav(request('/api/cue', dict(mood=cue, pitch=1.0, gain=1.0, seed=2)))

    for item in cues:
        res = json.loads(request('/api/patch', dict(spec=item['spec'], material=0.5, bounce=0.5, seed=5)))
        validate_wav(base64.b64decode(res['wav']))

    request('/api/gen', dict(act='unknown', energy=0.5, seed=1), expected=400)
    request('/api/patch', dict(spec='bad-spec', seed=1), expected=400)
    print('PASS: Soundboard, Cue Lab, Direct & Record, and all 6 vocal micro-cues verified')


if __name__ == '__main__':
    main()
