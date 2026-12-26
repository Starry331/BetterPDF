#!/usr/bin/env python3
"""Run the separate QA package on the selected Android emulator, then validate synthetic outputs."""
from pathlib import Path
import argparse, base64, hashlib, json, os, re, subprocess as sp, sys, zipfile
import xml.etree.ElementTree as ET

if not __debug__:
    sys.exit('Android checks require Python assertions to be enabled')
root=Path(__file__).resolve().parents[1]
os.chdir(root)
parser=argparse.ArgumentParser()
parser.add_argument('serial',help='ADB emulator serial, e.g. emulator-5554')
args=parser.parse_args()
if not re.fullmatch(r'emulator-\d+',args.serial):
    sys.exit('Use a dedicated emulator with only synthetic documents')
base=root/'work/android'
tools=root/'src-tauri/resources/runtime/bin'
apk=base/'app/BPDF-1.0.0-rc.1-android-arm64.apk'
out=base/'evidence'
out.mkdir(exist_ok=True)
(out/'results.json').unlink(missing_ok=True)
apk_hash=hashlib.sha256(apk.read_bytes()).hexdigest()
adb=Path(os.environ.get('ANDROID_HOME',base/'sdk'))/'platform-tools/adb'

def run(*args,timeout=150):
    return sp.check_output(args,text=True,timeout=timeout).strip()

def device(*cmd):
    return run(adb,'-s',args.serial,*cmd)

run(sys.executable,'scripts/android-apk.py','--checks')
for file in (apk,base/'test/checks.apk'):
    if 'Success' not in device('install','-r',file):
        raise RuntimeError('Installation failed')
installed=device('shell','pm','path','org.bpdf.mobile')
assert installed.startswith('package:') and '\n' not in installed
assert device('shell','sha256sum',installed[8:]).split()[0]==apk_hash
log=device('shell','am','instrument','-w','org.bpdf.mobile.checks/.Checks')
samples={}
for line in log.splitlines():
    if line.startswith('INSTRUMENTATION_STATUS: sample='):
        name,chunk=line.split('=',1)[1].split(',',1)
        samples.setdefault(name,[]).append(chunk)
    else:
        print(line,flush=True)
passed=re.findall(r'INSTRUMENTATION_STATUS: PASS=([a-z0-9_]+)',log)
with zipfile.ZipFile(apk) as z:
    expected={i[0] for i in json.loads(z.read('assets/tools.json'))}
    assert len(expected)==37 and expected==set(passed)
assert 'menu=37' in log and 'verified=37' in log and 'INSTRUMENTATION_CODE: -1' in log
for name in ['png-ocr.pdf','jpg-ocr.pdf','auto-ocr.pdf','Hans-ocr.pdf','Hant-ocr.pdf','Hans.docx','Hant.docx','odd.pdf','even.pdf','duplex.pdf','reverse.pdf','recovered.pdf','pdfa.pdf','ocr.pdf','created.docx','created.xlsx']+['scan.'+ext for ext in ('txt','md','docx','pptx','xlsx','epub')]:
    (out/name).write_bytes(base64.b64decode(''.join(samples[name]),validate=True))
from ocr_checks import verify_ocr
verify_ocr(out, tools, run)
for name,expected in [('odd',[1,3]),('even',[2]),('duplex',[1,3,2]),('reverse',[3,2,1])]:
    path=out/(name+'.pdf')
    assert int(run(tools/'qpdf','--show-npages',path))==len(expected)
    for i,n in enumerate(expected):
        assert f'Page {n}' in run(tools/'mutool','draw','-F','txt',path,str(i+1))
assert 'Recovery note' in run(tools/'mutool','show',out/'recovered.pdf','grep')
for name in ('pdfa','ocr'):
    pdf=out/(name+'.pdf')
    run(tools/'qpdf','--check',pdf)
    assert 'notebook' in run(tools/'mutool','draw','-F','txt',pdf).lower()
validator=root/'work/verapdf/install/verapdf'
assert run(validator,'--flavour','2b','--format','text',out/'pdfa.pdf').startswith('PASS')
for ext in ['txt','md','docx','pptx','xlsx','epub']:
    file=out/('scan.'+ext)
    if ext in ['txt','md']:
        text=file.read_text()
    else:
        with zipfile.ZipFile(file) as z:
            assert z.testzip() is None
            text=' '.join(''.join(ET.fromstring(z.read(n)).itertext()) for n in z.namelist() if n.endswith(('.xml','.xhtml')))
    assert 'notebook' in text.lower(),ext
assert hashlib.sha256(apk.read_bytes()).hexdigest()==apk_hash
summary=dict(platform=device('shell','getprop','ro.build.version.release'),abi=device('shell','getprop','ro.product.cpu.abi'),
             sha256=apk_hash,bytes=apk.stat().st_size,
             engine=passed,menu=37,pdfa2b=True,ocrExport=True,correctness='Synthetic fixtures in Android emulator')
(out/'results.json').write_text(json.dumps(summary,indent=2))
print(summary)
