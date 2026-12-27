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
from mobile_assets import assets, bundle_assets
args=[]
if qa:
    src=src/'checks'
    for f in (root/'work/mobile-build/fixtures').glob('bpdf-ui-*'):
        assets(f,out/'assets'/f.name[8:])
    for name in ('sample.pdf', 'sample.jpg', 'sample.png', 'Hans.pdf', 'Hant.pdf'):
        if not (out / 'assets' / name).is_file():
            sys.exit(f'Missing QA fixture {name}. Run scripts/ios-simulator.py --ui first.')
else:
    assets(root/'src-tauri/icons/icon.png',out/'res/drawable-nodpi/brand.png')
    run(bt/'aapt2','compile','--dir',out/'res','-o',out/'res.zip')
    args.append(out/'res.zip')
    bundle_assets(root,out/'assets','aarch64-linux-android')
    catalog=re.findall(r'Tool\("([^"]+)", "([^"]+)", "[^"]+", \.(\w+), "([^"]+)"\)',(root/'mobile/ios/Toolbox.swift').read_text())
    if len(catalog)!=40 or len({item[0] for item in catalog})!=len(catalog):sys.exit('Missing mobile tools')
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
apk=out/('checks.apk' if qa else 'BPDF-1.0.2-android-arm64.apk')
run(bt/'apksigner','sign','--ks',key,'--ks-pass','file:'+str(password),'--out',apk,out/'aligned.apk')
run(bt/'apksigner','verify','--verbose',apk)
print(apk)
