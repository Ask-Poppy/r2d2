#!/usr/bin/env python3
"""Score milestone 6 against docs/goal.md: at least 5 listeners new to Poppy,
at least 80% intent recognition, and a majority preferring the new voice in A/B."""
import argparse
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def score(key, results):
    answers = key['answers']
    listeners = [r for r in results if r.get('test') == key['id'] and r.get('heard_poppy_before') is False]
    per_intent, prefer = Counter(), Counter()
    totals = Counter()
    for r in listeners:
        for file, guess in r['recognition'].items():
            intent = answers[file]
            totals[intent] += 1
            per_intent[intent] += guess == intent
        for pick in r['pairs'].values():
            prefer[answers[pick].split('/')[1]] += 1
    heard = sum(totals.values())
    accuracy = sum(per_intent.values()) / heard if heard else 0.
    preference = prefer['new'] / sum(prefer.values()) if prefer else 0.
    return dict(listeners=len(listeners), excluded=len(results) - len(listeners), accuracy=accuracy,
                per_intent={i: per_intent[i] / totals[i] for i in totals}, prefer_new=preference,
                passed=len(listeners) >= 5 and accuracy >= .8 and preference > .5)


def selftest():
    key = dict(id='t', answers={'a.wav': 'ready', 'b.wav': 'wrong', 'x.wav': 'ready/today', 'y.wav': 'ready/new'})
    good = dict(test='t', heard_poppy_before=False, recognition={'a.wav': 'ready', 'b.wav': 'wrong'}, pairs={'0': 'y.wav'})
    bad = dict(good, recognition={'a.wav': 'happy', 'b.wav': 'wrong'}, pairs={'0': 'x.wav'})
    insider = dict(good, heard_poppy_before=True)
    s = score(key, [good] * 4 + [bad] + [insider])
    assert s['listeners'] == 5 and s['excluded'] == 1
    assert abs(s['accuracy'] - .9) < 1e-9 and s['per_intent']['wrong'] == 1.
    assert abs(s['prefer_new'] - .8) < 1e-9 and s['passed']
    assert not score(key, [good] * 4)['passed']
    print('selftest ok')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dir', type=Path, default=ROOT / 'output/blind-test')
    parser.add_argument('--selftest', action='store_true')
    args = parser.parse_args()
    if args.selftest:
        return selftest()
    key = json.loads((args.dir / 'key.json').read_text())
    results = [json.loads(p.read_text()) for p in sorted((args.dir / 'results').glob('*.json'))]
    print(json.dumps(score(key, results), indent=2))


if __name__ == '__main__':
    main()
