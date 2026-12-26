#!/usr/bin/env python3
"""Build the pinned static MuPDF engine. Use only local, checksum-verified sources."""
from pathlib import Path
import argparse,hashlib,json,os,subprocess as sp

root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
parser.add_argument('platform',choices=['host','simulator','device'])
args=parser.parse_args()
sim=args.platform=='simulator'
device=args.platform=='device'
spec=next(x for x in json.loads((root/'scripts/native-sources.json').read_text()) if x['archive'].startswith('mupdf-'))
archive=root/'work/runtime-sources'/spec['archive']
if hashlib.sha256(archive.read_bytes()).hexdigest()!=spec['sha256']:
    raise SystemExit('MuPDF source checksum mismatch')
folder=root/'work/mobile-build'
folder.mkdir(parents=True,exist_ok=True)
source=folder/spec['directory']
if not source.exists():
    sp.run(['tar','-xzf',archive,'-C',folder],check=True)
out='build/iphoneos-ocr' if device else 'build/ios-ocr' if sim else 'build/host-ocr'
flags=['-DFZ_ENABLE_JS=0']
make=['make','-j4','build=release','OUT='+out,'HAVE_X11=no','HAVE_GLUT=no','HAVE_LIBCRYPTO=no','USE_SYSTEM_LIBS=no','USE_TESSERACT=yes','USE_LIBARCHIVE=no','USE_CURL=no']
if sim or device:
    platform='iphonesimulator' if sim else 'iphoneos'
    sdk=sp.check_output(['xcrun','--sdk',platform,'--show-sdk-path'],text=True).strip()
    flags+=['-target arm64-apple-ios18.0'+('-simulator' if sim else ''),f'-isysroot "{sdk}"',f'-I"{root}/mobile/native/ios"']
    make+=[f'CC=xcrun --sdk {platform} clang',f'CXX=xcrun --sdk {platform} clang++']
sp.run(make+['XCFLAGS='+' '.join(flags),'libs'],cwd=source,check=True)
env=dict(os.environ,TESSDATA_PREFIX=str(root/"src-tauri/resources/runtime/tessdata"),BPDF_MUPDF_ROOT=str(source),BPDF_MUPDF_LIB=str(source/out),IPHONEOS_DEPLOYMENT_TARGET='18.0')
cmd=['cargo','build' if sim or device else 'test','--locked','--manifest-path',str(root/'mobile/Cargo.toml')]
if device:cmd+=['--target','aarch64-apple-ios','--release']
if sim:cmd+=['--target','aarch64-apple-ios-sim']
sp.run(cmd,cwd=root,env=env,check=True)
