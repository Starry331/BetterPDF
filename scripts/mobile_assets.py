"""Collect pinned offline models and notices from the actual target dependencies."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess as sp
import sys

def assets(path,target):
    target.parent.mkdir(exist_ok=True,parents=True)
    shutil.copyfile(path,target)

def bundle_assets(root, destination, target):
    from interface_assets import bundle_interface
    bundle_interface(root, destination)
    models={}
    for lang,digest in [('eng','7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2'),('chi_sim','a5fcb6f0db1e1d6d8522f39db4e848f05984669172e584e8d76b6b3141e1f730'),('chi_tra','529c5b5797d64b126065cd55f2bb4c7fd7b15790798091b1ff259941a829330b')]:
        name=lang+'.traineddata'
        f=root/'src-tauri/resources/runtime/tessdata'/name
        if hashlib.sha256(f.read_bytes()).hexdigest()!=digest:sys.exit('Unexpected OCR model')
        assets(f,destination/'tessdata'/name)
        models[name]=digest
    if target=='aarch64-linux-android':
        (destination/'ocr-models.json').write_text(json.dumps(models,sort_keys=True))
    notices=destination/'licenses'
    assets(root/'LICENSE',notices/'AGPL-3.0.txt')
    assets(root/'licenses/tessdata-fast/LICENSE',notices/'tessdata-fast.txt')
    spec=json.loads((root/'scripts/native-sources.json').read_text())[0]
    mu=root/'work/mobile-build'/spec['directory']
    assets(mu/'COPYING',notices/'MuPDF.txt')
    assets(mu/'thirdparty/README',notices/'MuPDF-third-party.txt')
    for folder in (mu/'thirdparty',mu/'resources/fonts'):
        for license_file in folder.glob('*/*'):
            if license_file.is_file() and license_file.name.upper().startswith(('COPYING','LICENSE','OFL','NOTICE','README.IJG')):
                assets(license_file,notices/'MuPDF'/license_file.relative_to(mu))
    crates=json.loads(sp.check_output(['cargo','metadata','--offline','--locked','--format-version','1','--manifest-path','mobile/Cargo.toml','--filter-platform',target]))
    packages=[]
    for crate in crates['packages']:
        name=crate['name']+'-'+crate['version']
        packages.append({k:crate[k] for k in ('name','version','license','repository')})
        if crate['source'] is None:continue
        for f in Path(crate['manifest_path']).parent.iterdir():
            if f.is_file() and f.name.upper().startswith(('COPYING','LICENSE','NOTICE','UNLICENSE')):
                assets(f,notices/'Rust'/name/f.name)
    (notices/'sources.json').write_text(json.dumps(dict(native=spec,crates=packages),indent=2))
