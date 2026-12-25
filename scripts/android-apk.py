#!/usr/bin/env python3
"""Assemble an offline arm64 APK with local Android SDK 35 tools. Keep keys outside the checkout."""
import os,sys,subprocess as sp,shutil,hashlib,zipfile,re,json,secrets
from pathlib import Path
root=Path(__file__).resolve().parents[1]
os.chdir(root)
work=root/'work/android'
src=root/'mobile/android'
sdk=os.getenv('ANDROID_HOME')
bt=Path(sdk)/'build-tools/35.0.0' if sdk else work/'build-tools/android-15'
jar=(Path(sdk)/'platforms' if sdk else work/'platform')/'android-35/android.jar'
qa='--checks' in sys.argv
out=work/('test' if qa else 'app')
if out.exists():shutil.rmtree(out)
out.mkdir()
def run(*args):
    sp.run([str(x) for x in args],check=True)
def assets(path,target):
    target.parent.mkdir(exist_ok=True,parents=True)
    shutil.copyfile(path,target)
args=[]
if qa:
    src=src/'checks'
    for f in (root/'work/mobile-build/fixtures').glob('bpdf-ui-*'):
        assets(f,out/'assets'/f.name[8:])
    if not (out/'assets/sample.pdf').exists():sys.exit('Prepare mobile fixtures first')
else:
    assets(root/'src-tauri/icons/icon.png',out/'res/drawable-nodpi/brand.png')
    run(bt/'aapt2','compile','--dir',out/'res','-o',out/'res.zip')
    args.append(out/'res.zip')
    for lang,digest in [('eng','7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2'),('chi_sim','a5fcb6f0db1e1d6d8522f39db4e848f05984669172e584e8d76b6b3141e1f730'),('chi_tra','529c5b5797d64b126065cd55f2bb4c7fd7b15790798091b1ff259941a829330b')]:
        name=lang+'.traineddata'
        f=root/'src-tauri/resources/runtime/tessdata'/name
        if hashlib.sha256(f.read_bytes()).hexdigest()!=digest:sys.exit('Unexpected OCR model')
        assets(f,out/'assets/tessdata'/name)
    notices=out/'assets/licenses'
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
    crates=json.loads(sp.check_output(['cargo','metadata','--offline','--locked','--format-version','1','--manifest-path','mobile/Cargo.toml','--filter-platform','aarch64-linux-android']))
    packages=[]
    for crate in crates['packages']:
        name=crate['name']+'-'+crate['version']
        packages.append({k:crate[k] for k in ('name','version','license','repository')})
        if crate['source'] is None:continue
        for f in Path(crate['manifest_path']).parent.iterdir():
            if f.is_file() and f.name.upper().startswith(('COPYING','LICENSE','NOTICE','UNLICENSE')):
                assets(f,notices/'Rust'/name/f.name)
    (notices/'sources.json').write_text(json.dumps(dict(native=spec,crates=packages),indent=2))
    catalog=re.findall(r'Tool\("([^"]+)", "([^"]+)", "[^"]+", \.(\w+), "([^"]+)"\)',(root/'mobile/ios/Toolbox.swift').read_text())
    if len(catalog)!=37:sys.exit('Missing mobile tools')
    (out/'assets/tools.json').write_text(json.dumps(catalog,ensure_ascii=False))
run(bt/'aapt2','link','-o',out/'base.apk','-I',jar,'--manifest',src/'AndroidManifest.xml','-A',out/'assets',*args)
run('javac','--release','11','-encoding','UTF-8','-classpath',jar,'-d',out/'classes',*src.glob('*.java'))
run(bt/'d8','--lib',jar,'--min-api','29','--output',out,*(out/'classes').rglob('*.class'))
with zipfile.ZipFile(out/'base.apk','a',zipfile.ZIP_DEFLATED) as z:
    z.write(out/'classes.dex','classes.dex')
    if not qa:z.write(work/'lib/arm64-v8a/libbetterpdf.so','lib/arm64-v8a/libbetterpdf.so')
run(bt/'zipalign','-f','-P','16','4',out/'base.apk',out/'aligned.apk')
home=Path.home()/'.local/share/BPDF/android-dev'
home.mkdir(exist_ok=True,parents=True,mode=0o700)
key=home/'preview.p12'
password=home/'preview.password'
os.umask(0o077)
if not key.exists():
    if not password.exists():password.write_text(secrets.token_hex(28))
    run('keytool','-genkeypair','-alias','preview','-keystore',key,'-keyalg','RSA','-keysize','3072','-validity','10000','-dname','CN=BPDF Development Preview','-storepass:file',password)
apk=out/('checks.apk' if qa else 'BPDF-dev.8-android-arm64.apk')
run(bt/'apksigner','sign','--ks',key,'--ks-pass','file:'+str(password),'--out',apk,out/'aligned.apk')
run(bt/'apksigner','verify','--verbose',apk)
print(apk)
