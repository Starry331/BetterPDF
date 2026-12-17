#!/usr/bin/env python3
"""Package the latest local app without claiming full-release acceptance or signing."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path
from dmgbuild import build_dmg
root=Path(__file__).resolve().parents[1]
app=root/'src-tauri/target/release/bundle/macos/BPDF.app'
parser=argparse.ArgumentParser()
parser.add_argument('--output-dir',type=Path,default=root/'outputs')
parser.add_argument('--verified-app',type=Path,help='Package the exact signed app from a previous build')
args=parser.parse_args()
if args.verified_app:app=args.verified_app.resolve()
out=args.output_dir.resolve()
out.mkdir(parents=True,exist_ok=True)
subprocess.run(['python3',str(root/'scripts/verify-bundle.py'),str(app),'--report',str(root/'work/bundle-verification.json')],check=True)
with tempfile.TemporaryDirectory(prefix='dmg-',dir=root/'work') as temp:
    temp=Path(temp)
    packaged=app
    if not args.verified_app:
        packaged=temp/'BPDF.app'
        shutil.copytree(app,packaged,symlinks=True)
        for metadata in packaged.rglob('.DS_Store'):
            metadata.unlink()
        subprocess.run(['codesign','--force','--sign','-',str(packaged)],check=True)
    subprocess.run(['codesign','--verify','--strict',str(packaged)],check=True)
    support=temp/'.Documentation'
    support.mkdir()
    for source in ['docs/STATUS.md','docs/PRESSURE_TESTS.md','LICENSE']:
        shutil.copyfile(root/source,support/Path(source).name)
    background=temp/'install.tiff'
    subprocess.run(['xcrun','swift',str(root/'scripts/dmg-background.swift'),str(background)],check=True)
    target=temp/'BetterPDF-latest-macOS-arm64.dmg'
    build_dmg(str(target),'Better PDF',settings={
        'format':'UDZO','filesystem':'APFS','size':'850m',
        'files':[(str(packaged),'BPDF.app'),str(support)],
        'symlinks':{'Applications':'/Applications'},
        'window_rect':((250,180),(560,280)),
        'icon_locations':{'BPDF.app':(137,128),'Applications':(423,128)},
        'icon_size':112,'text_size':14,
        'background':str(background),'show_toolbar':False,'show_sidebar':False,
        'show_status_bar':False,'show_pathbar':False,'default_view':'icon-view',
        'include_list_view_settings':False,
    })
    subprocess.run(['hdiutil','verify',str(target)],check=True)
    destination=out/target.name;os.replace(target,destination)
    h=hashlib.sha256()
    with destination.open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):h.update(block)
    (out/'SHA256SUMS-latest.txt').write_text(f'{h.hexdigest()}  {destination.name}\n')
    print(json.dumps({'dmg':str(destination),'bytes':destination.stat().st_size,'sha256':h.hexdigest()}))
