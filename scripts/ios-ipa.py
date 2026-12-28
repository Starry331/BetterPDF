#!/usr/bin/env python3
"""Assemble a device-only iOS archive for private re-signing, with no embedded user profile."""
import hashlib
import json
from pathlib import Path
import os
import plistlib
import shutil
import subprocess as sp
import sys
import tempfile
import zipfile

from mobile_assets import bundle_assets

root = Path(__file__).resolve().parents[1]
os.chdir(root)
out = root / 'work/mobile-build'
out.mkdir(parents=True, exist_ok=True)
ios = root / 'mobile/ios'

def run(*args):
    return sp.check_output(args, text=True).strip()

sp.run([sys.executable, 'scripts/mobile-engine.py', 'device'], check=True)
with tempfile.TemporaryDirectory(dir=out) as folder:
    temp = Path(folder)
    app = temp / 'Payload/BPDF.app'
    app.mkdir(parents=True)
    icons = temp/'Assets.xcassets/AppIcon.appiconset'
    icons.mkdir(parents=True)
    metadata = dict(version=1, author='xcode')
    (icons.parent/'Contents.json').write_text(json.dumps(dict(info=metadata)))
    run('sips','-z','1024','1024','src-tauri/icons/icon.png','--out',icons/'AppIcon.png')
    (icons/'Contents.json').write_text(json.dumps(dict(info=metadata,images=[
        dict(filename='AppIcon.png',idiom='universal',platform='ios',size='1024x1024')])))
    run('xcrun','actool',icons.parent,'--platform','iphoneos','--minimum-deployment-target','18.0',
        '--target-device','iphone','--target-device','ipad','--app-icon','AppIcon',
        '--output-partial-info-plist',temp/'icons.plist','--compile',app)
    info = plistlib.loads((temp/'icons.plist').read_bytes())
    info.update(CFBundleIdentifier='org.bpdf.mobile',CFBundleName='BPDF',CFBundleDisplayName='Better PDF',
        CFBundleExecutable='BPDF',CFBundleInfoDictionaryVersion='6.0',CFBundleDevelopmentRegion='zh-Hans',
        CFBundleVersion='18',CFBundleShortVersionString='1.0.3',CFBundlePackageType='APPL',
        CFBundleSupportedPlatforms=['iPhoneOS'],UIDeviceFamily=[1,2],MinimumOSVersion='18.0',
        LSRequiresIPhoneOS=True,UIRequiredDeviceCapabilities=['arm64'],UILaunchScreen={},
        NSCameraUsageDescription='拍摄纸质文件，在本机扫描并生成 PDF。', NSLocalNetworkUsageDescription='与同一局域网中的 BPDF 用户协作编辑所选文档。',
        UIApplicationSceneManifest={'UIApplicationSupportsMultipleScenes':False})
    assert info.get('CFBundleIcons') and (app/'Assets.car').exists()
    (app/'Info.plist').write_bytes(plistlib.dumps(info))
    bundle_assets(root, app, 'aarch64-apple-ios')
    sdk = run('xcrun','--sdk','iphoneos','--show-sdk-path')
    run('xcrun','--sdk','iphoneos','swiftc','-Osize','-whole-module-optimization','-parse-as-library',
        '-target','arm64-apple-ios18.0','-sdk',sdk,'-import-objc-header',ios/'Bridge.h',
        *sorted(ios.glob('*.swift')),'-L','mobile/target/aarch64-apple-ios/release',
        '-lbpdf_mobile','-lc++','-lz','-framework','Security','-framework','SystemConfiguration',
        '-Xlinker','-dead_strip','-o',app/'BPDF')
    run('xcrun','strip','-x',app/'BPDF')
    commands=run('xcrun','vtool','-show-build',app/'BPDF')
    assert 'platform IOS' in commands and 'SIMULATOR' not in commands and 'minos 18.0' in commands
    for line in run('xcrun','otool','-L',app/'BPDF').splitlines()[1:]:
        if not line.strip().startswith(('/usr/lib/','/System/Library/')):
            raise ValueError('Unexpected dynamic library '+line)
    run('codesign','--force','--sign','-','--timestamp=none',app)
    run('codesign','--verify','--strict',app)
    candidate=temp/'device.ipa'
    run('ditto','-c','-k','--norsrc','--keepParent',app.parent,candidate)
    with zipfile.ZipFile(candidate) as z:
        assert z.testzip() is None
        assert 'Payload/BPDF.app/BPDF' in z.namelist()
        assert len([n for n in z.namelist() if n.endswith('.traineddata')])==3
        assert not any(n.endswith(('.mobileprovision','.p12','.key')) for n in z.namelist())
    dest=out/'BPDF-1.0.3-iOS-resign.ipa'
    candidate.replace(dest)
    print(json.dumps(dict(name=dest.name,bytes=dest.stat().st_size,sha256=hashlib.sha256(dest.read_bytes()).hexdigest(),
        appBytes=sum(p.stat().st_size for p in app.rglob('*') if p.is_file()),requiresSigning=True)))
