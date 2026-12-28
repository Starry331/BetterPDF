"""Build-time contract shared by the two native mobile shells and the desktop UI."""
import json
import re
from pathlib import Path


def load_catalog(root: Path):
    index = json.loads((root/'src/lib/tool-index.json').read_text())
    swift = (root/'mobile/ios/Toolbox.swift').read_text()
    rows = re.findall(r'Tool\("([^"]+)", "([^"]+)", "[^"]+", \.(\w+), "([^"]+)"\)', swift)
    desktop = (root/'src/lib/catalog.ts').read_text()
    desktop_ids = set(re.findall(r"^ \['(\w+)',", desktop, re.M))
    desktop_ids.update(re.findall(r"\{id:'(\w+)',group:'edit'", desktop))
    metadata = {value['mobile']: value for value in index.values()}
    if (len(index) != 40 or set(index) != desktop_ids or len(rows) != len(index)
            or len(metadata) != len(rows) or {r[0] for r in rows} != set(metadata)):
        raise ValueError('Desktop and mobile tool IDs diverged')
    for key, title, group, detail in rows:
        if title != metadata[key]['zh']:
            raise ValueError(f'Inconsistent tool title {key}')
    return rows, metadata


def bundle_interface(root: Path, destination: Path):
    rows, info = load_catalog(root)
    translations = json.loads((root/'mobile/en.json').read_text())
    missing = {s for _, title, _, detail in rows for s in (title, detail) if not translations.get(s)}
    if missing:
        raise ValueError(f'Missing mobile translations: {sorted(missing)}')
    destination.mkdir(exist_ok=True, parents=True)
    (destination/'en.json').write_bytes((root/'mobile/en.json').read_bytes())
    assets = destination/'themes'
    assets.mkdir(exist_ok=True, parents=True)
    themes = json.loads((root/'src/lib/themes.json').read_text())
    if len(themes) != 10 or len({t['id'] for t in themes}) != 10:
        raise ValueError('Invalid themes')
    for theme in themes:
        if theme.get('scene'):
            for lighting in ['day', 'night']:
                name = f"{theme['id']}-{lighting}.jpg"
                (assets/name).write_bytes((root/'public/themes'/name).read_bytes())
    (destination/'themes.json').write_text(json.dumps(themes,ensure_ascii=False))
    words = {k:' '.join([v['en'], v['keywords']]) for k,v in info.items()}
    (destination/'tool-terms.json').write_text(json.dumps(words,ensure_ascii=False))
    (destination/'tools.json').write_text(json.dumps([list(r)+[words[r[0]]] for r in rows],ensure_ascii=False))


def android_icons(root: Path, folder: Path):
    folder.mkdir(parents=True,exist_ok=True)
    for k, v in load_catalog(root)[1].items():
        if not re.fullmatch('[a-z0-9_]+',k) or not re.fullmatch(r'[a-zA-Z0-9 .,\-]+',v['path']):
            raise ValueError('Invalid icon')
        (folder/f"tool_{k}.xml").write_text(f'''<vector xmlns:android="http://schemas.android.com/apk/res/android"
  android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">
  <path android:strokeColor="#FF000000" android:strokeWidth="1.8"
    android:strokeLineJoin="round" android:strokeLineCap="round" android:pathData="{v['path']}"/>
</vector>''')
