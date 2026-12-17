#!/usr/bin/env python3
"""Inspect the mounted Finder layout with the same dependencies as packaging."""
import os
import sys
from pathlib import Path
from ds_store import DSStore

mount = Path(sys.argv[1])
visible = sorted(p.name for p in mount.iterdir() if not p.name.startswith('.'))
if visible != ['Applications', 'BPDF.app'] or os.readlink(mount/'Applications') != '/Applications':
    raise SystemExit('Unexpected items or installation destination')
for item in ['.background.tiff','.Documentation/LICENSE']:
    if not (mount/item).is_file():
        raise SystemExit(f'Missing {item}')
with DSStore.open(str(mount/'.DS_Store'), 'r') as ds:
    window = ds['.']['bwsp']
    view = ds['.']['icvp']
    if any(window.get(key) for key in ('ShowSidebar','ShowStatusBar','ShowToolbar','ShowPathbar')):
        raise SystemExit('Finder chrome should be hidden')
    if view['backgroundType'] != 2 or not view['backgroundImageAlias']:
        raise SystemExit('Missing installation background')
    if ds['BPDF.app']['Iloc'] != (137,128) or ds['Applications']['Iloc'] != (423,128):
        raise SystemExit('Icons must be aligned on opposite sides of the arrow')
print('OK: BPDF.app -> /Applications')
