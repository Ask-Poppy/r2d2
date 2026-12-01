#!/usr/bin/env python3
"""Make the firmware's vendored r2d2-audio an exact copy of this repo's library.

This repo is the single source. The firmware keeps its own Cargo.toml; the
library sources, build.rs and poppy.character are copied. `--check` changes
nothing and exits 1 when the copy has drifted.
"""
import argparse
import filecmp
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT.parent / 'device/firmware/rust/vendor/r2d2-audio'


def sources():
    # The CLI (src/bin) is host-only; the device never builds it.
    files = [p for p in sorted((ROOT / 'src').glob('*.rs'))]
    return [(p, VENDOR / 'src' / p.name) for p in files] + [
        (ROOT / 'build.rs', VENDOR / 'build.rs'),
        (ROOT / 'poppy.character', VENDOR / 'poppy.character'),
        (ROOT / 'poppy.cues', VENDOR / 'poppy.cues'),
    ]


def main():
    global VENDOR
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='report drift only')
    parser.add_argument('--vendor', type=Path, default=VENDOR, help='another firmware copy, e.g. a scratch checkout')
    args = parser.parse_args()
    VENDOR = args.vendor.resolve()
    if not VENDOR.is_dir():
        raise SystemExit(f'firmware copy not found: {VENDOR}')
    pairs = sources()
    wanted = {dst.name for _, dst in pairs if dst.parent.name == 'src'}
    extra = [p for p in (VENDOR / 'src').glob('*.rs') if p.name not in wanted]
    changed = [dst for src, dst in pairs if not dst.exists() or not filecmp.cmp(src, dst, shallow=False)]
    for dst in changed:
        print(('differs ' if dst.exists() else 'missing ') + str(dst.relative_to(VENDOR)))
    for p in extra:
        print('extra   ' + str(p.relative_to(VENDOR)))
    if args.check:
        sys.exit(1 if changed or extra else 0)
    for src, dst in pairs:
        shutil.copyfile(src, dst)
    # shortcut: extra vendored files are reported, not deleted; remove them by hand once reviewed.
    print(f'synced {len(pairs)} files into {VENDOR}')


if __name__ == '__main__':
    main()
