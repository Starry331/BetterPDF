#!/usr/bin/env python3
"""Build the native engine lab and exercise it against the desktop adapter."""
import argparse
import json,hashlib,sys
import struct
import os
import plistlib
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
import time
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
args = argparse.ArgumentParser()
args.add_argument('--verify', action='store_true')
args.add_argument('--ui',action='store_true')
options = args.parse_args()
bundle = 'org.bpdf.mobile.engine-lab'
out = root/'work/mobile-build'
ios = root/'mobile/ios'
tools = root/'src-tauri/resources/runtime/bin'


def run(*cmd, **kwargs):
    return sp.check_output(cmd, text=True, **kwargs).strip()


def sim(*cmd, **kwargs):
    return run('xcrun','simctl',*cmd,**kwargs)


def build():
    sp.run(['python3','scripts/mobile-engine.py','simulator'],check=True)
    app = out/'BPDF.app'
    app.mkdir(exist_ok=True)
    sdk = run('xcrun','--sdk','iphonesimulator','--show-sdk-path')
    run('xcrun','--sdk','iphonesimulator','swiftc','-D','DEBUG','-parse-as-library',
        '-target','arm64-apple-ios18.0-simulator','-sdk',sdk,
        '-import-objc-header',ios/'Bridge.h',*sorted(ios.glob('*.swift')),
        '-L','mobile/target/aarch64-apple-ios-sim/debug','-lbpdf_mobile','-lc++','-lz',
        '-framework','Security','-framework','SystemConfiguration','-o',app/'BPDF')
    info = dict(CFBundleIdentifier=bundle,CFBundleExecutable='BPDF',CFBundleDisplayName='Better PDF',
                CFBundleVersion='18',CFBundleShortVersionString='1.0.3',CFBundlePackageType='APPL',
                CFBundleSupportedPlatforms=['iPhoneSimulator'],UIDeviceFamily=[1,2],MinimumOSVersion='18.0',
                NSCameraUsageDescription='拍摄纸质文件，在本机扫描并生成 PDF。', NSLocalNetworkUsageDescription='与同一局域网中的 BPDF 用户协作编辑所选文档。',
                CFBundleIconFiles=['Icon'],UILaunchScreen={},
                UIApplicationSceneManifest={'UIApplicationSupportsMultipleScenes':False})
    (app/'Info.plist').write_bytes(plistlib.dumps(info))
    shutil.copyfile(root/'src-tauri/icons/icon.png',app/'Icon.png')
    shutil.copyfile(root/'src-tauri/icons/icon.png',app/'Brand.png')
    from interface_assets import bundle_interface
    bundle_interface(root,app)
    models=app/'tessdata'
    models.mkdir(exist_ok=True)
    for lang,expected in {
        'eng':'7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2',
        'chi_sim':'a5fcb6f0db1e1d6d8522f39db4e848f05984669172e584e8d76b6b3141e1f730',
        'chi_tra':'529c5b5797d64b126065cd55f2bb4c7fd7b15790798091b1ff259941a829330b'
    }.items():
        name=lang+'.traineddata'
        data=(root/'src-tauri/resources/runtime/tessdata'/name).read_bytes()
        if hashlib.sha256(data).hexdigest()!=expected:
            raise ValueError('OCR model checksum mismatch '+lang)
        (models/name).write_bytes(data)
    run('codesign','--force','--sign','-',app)
    return app


def wait(folder,name,proc):
    for _ in range(1000):
        if (folder/'failed').exists():
            raise RuntimeError((folder/'failed').read_text())
        if (folder/name).exists():
            return
        if proc.poll() not in (None,0):
            raise RuntimeError('Desktop adapter exited')
        time.sleep(.1)
    raise TimeoutError(name)


def inspect(folder):
    for name,expected in [('odd',[1,3]),('even',[2]),('duplex',[1,3,2]),('reverse',[3,2,1])]:
        path=folder/(name+'.pdf')
        assert int(run(tools/'qpdf','--show-npages',path))==len(expected)
        for i,n in enumerate(expected):
            assert f'Page {n}' in run(tools/'mutool','draw','-F','txt',path,str(i+1))
    assert 'Recovery note' in run(tools/'mutool','show',folder/'recovered.pdf','grep')
    for name,n in [('sample',3),('extract',1),('delete',2),('repair',3),('flatten',3),
                   ('rotate',3),('unlock',3),('mac-host',3),('mobile-host',3),('note',3),
                   ('blank_page',4),('page_numbers',3),('clear_reviews',3)]:
        path=folder/(name+'.pdf')
        run(tools/'qpdf','--check',path)
        assert int(run(tools/'qpdf','--show-npages',path))==n, name
    for name,n in [('crop',3),('reverse',3),('merge',6),('gray',3),('raster',3),('field',3),
                   ('compress',1),('light',1),('balanced',1),('strong',1),('tiny',1)]:
        path=folder/(name+'.pdf')
        run(tools/'qpdf','--check',path)
        assert int(run(tools/'qpdf','--show-npages',path))==n,name
    for ext in ('docx','pptx','xlsx'):
        for stage, word in [('from','Notebook'),('edited','移动端编辑')]:
            path=folder/f'{stage}-{ext}.pdf'
            run(tools/'qpdf','--check',path)
            actual=run(tools/'mutool','draw','-F','txt',path)
            assert word in actual,(stage,ext,actual[:120])
            if ext=='pptx':
                assert int(run(tools/'qpdf','--show-npages',path))==3
                for page in range(1,4):
                    assert f'Page {page}' in run(tools/'mutool','draw','-F','txt',path,str(page))
            if ext=='xlsx':
                assert '12.5' in actual and 'Price' in actual and 'Quantity' in actual
            print('Verified reflow',stage,ext)
    validator=root/'work/verapdf/install/verapdf'
    for name in ('pdfa','photo-archive','mixed-archive','scanned-archive'):
        target=folder/(name+'.pdf')
        run(tools/'qpdf','--check',target)
        assert int(run(tools/'qpdf','--show-npages',target))==(3 if name in ('pdfa','mixed-archive') else 1)
        if validator.is_file():
            assert run(validator,'--flavour','2b','--format','text',target).startswith('PASS'),name
            print('veraPDF 2b passed', name)
    assert 'Notebook' in run(tools/'mutool','draw','-F','txt',folder/'pdfa.pdf')
    run(tools/'qpdf','--check',folder/'ocr.pdf')
    assert 'Notebook' in run(tools/'mutool','draw','-F','txt',folder/'ocr.pdf')
    import xml.etree.ElementTree as ET
    from ocr_checks import verify_ocr
    verify_ocr(folder, tools, run)
    for case in ('mixed','photo','scanned'):
        for fmt in ('docx','pptx','xlsx','md','txt','epub'):
            if case=='photo' and fmt in ('xlsx','txt'):continue
            run(sys.executable,'tests/check-conversion.py',folder/(case+'.'+fmt),case)
            print('Conversion passed',case,fmt)
    size={k:(folder/(k+'.pdf')).stat().st_size for k in ['scan','compress','light','balanced','strong','tiny']}
    print('Compression sample bytes',size)
    assert max(list(size.values())[1:]) < size['scan']
    assert size['light']>size['balanced']>size['strong']>size['tiny']
    with zipfile.ZipFile(folder/'split.zip') as z:
        assert len(z.namelist())==3 and z.testzip() is None
        for i in range(1,4):
            page = folder/'page.pdf'
            page.write_bytes(z.read(f'Page-{i:05}.pdf'))
            assert int(run(tools/'qpdf','--show-npages',page))==1
            assert f'Page {i}' in run(tools/'mutool','draw','-F','txt',page)
    assert 'Page 3' in run(tools/'mutool','draw','-F','txt',folder/'reverse.pdf','1')
    for name in ['page','from-caj','from-hn','from-txt','from-epub','from-png','from-jpg']:
        image=folder/(name+'.png')
        assert image.read_bytes()[:8]==b'\x89PNG\r\n\x1a\n'
        run(tools/'mutool','draw','-q','-r','20','-o',folder/'decode.png',image)
    for k in ['caj','hn','txt','epub','png','jpg']:
        f=folder/('from-'+k+'.pdf')
        run(tools/'qpdf','--check',f)
        n=int(run(tools/'qpdf','--show-npages',f))
        assert n=={'hn':2,'caj':3,'png':1,'jpg':1}.get(k,n) and n>0
        if k in ['txt','epub','caj']:
            assert 'Notebook' in run(tools/'mutool','draw','-F','txt',f),k
    run(tools/'mutool','draw','-r','10','-F','ppm','-o',folder/'hn%d.ppm',folder/'from-hn.pdf')
    def pixels(n):
        _,bounds,_,data=(folder/f'hn{n}.ppm').read_bytes().split(b'\n',3)
        w,h=map(int,bounds.split())
        return [data[j*w*3:(j+1)*w*3] for j in range(h)]
    a,b=pixels(1),pixels(2)
    assert a!=b and sum(abs(x-y) for x,y in zip(b''.join(a), b''.join(reversed(b))))/len(b''.join(a))<2
    def show(name,key):
        return run(tools/'mutool','show',folder/(name+'.pdf'),key)
    assert '420 595' in show('resize','pages/1/MediaBox')
    assert '595 842' in show('resize','pages/2/MediaBox')
    assert 'Alice' in show('resize','pages/1/Annots/*/V')
    assert 'Notebook' in run(tools/'mutool','draw','-q','-F','txt',folder/'resize.pdf','1')
    for i,number in enumerate([2,3,1],1):
        assert f'Page {number}' in run(tools/'mutool','draw','-q','-F','txt',folder/'reorder.pdf',str(i))
    for k in ['resize','reorder','watermark','removed']:
        run(tools/'qpdf','--check',folder/(k+'.pdf'))
    for k in ['sample','watermark','removed']:
        run(tools/'mutool','draw','-q','-o',folder/(k+'.png'),folder/(k+'.pdf'),'1')
    assert (folder/'sample.png').read_bytes()!=(folder/'watermark.png').read_bytes()
    assert (folder/'sample.png').read_bytes()==(folder/'removed.png').read_bytes()
    assert 'Olivia' in show('field','pages/1/Annots/*/V')
    assert 'Olivia' in show('field','pages/1/Annots/1/AP/N')
    assert '18 18 577 824' in show('crop','pages/1/CropBox')
    assert show('rotate','pages/1/Rotate')=='90'
    assert 'Widget' not in show('flatten','pages/1/Annots/*/Subtype')
    for name,text in [('note','Mobile note'),('mac-host','Guest on iPhone'),('mobile-host','Guest on Mac')]:
        assert text in show(name,'pages/1/Annots/*/Contents'),name
    for ext in ('docx','pptx','xlsx','epub'):
        for base in (['to_epub'] if ext=='epub' else ['edited','to_'+ext]):
            with zipfile.ZipFile(folder/(base+'.'+ext)) as f:
                assert f.testzip() is None
                assert any(('移动端编辑' if base=='edited' else 'Notebook').encode() in f.read(n)
                           for n in f.namelist() if n.endswith(('xml','xhtml'))),base
    for ext in ('txt','md'):
        assert 'Notebook' in (folder/('to_'+ext+'.'+ext)).read_text()


def chinese_scans(folder):
    # Generate native text with the bundled font, then strip it by rendering
    # one image. A text-only export must actually call the mobile OCR library.
    request=folder/'fixture-request.json'
    def generate(**payload):
        request.write_text(json.dumps(payload),encoding='utf-8')
        run(tools/'mutool','run','src-tauri/resources/engine/worker.js',request)
    source=folder/'plain.pdf'
    generate(action='fixture',pages=1,output=str(source))
    wrap=folder/'wrap.js'
    wrap.write_text("""var doc=new PDFDocument(),img=doc.addImage(new Image(scriptArgs[0]));
doc.insertPage(-1,doc.addPage([0,0,595,842],0,{XObject:{Im:img}},'q 595 0 0 842 0 0 cm /Im Do Q'));
doc.save(scriptArgs[1],'compress');""")
    for name,text in [
        ('Hans','中文文字识别测试\n本地处理保护文档内容\n阅读编辑转换提高工作效率'),
        ('Hant','繁體中文文字識別測試\n本地處理保護文件內容\n閱讀編輯轉換提高工作效率')]:
        edited=folder/'text.pdf'
        generate(action='edit',input=str(source),output=str(edited),
                 edit=dict(kind='text',insert=True,page=0,rect=[50,150,550,320],size=24,font='zh-'+name,text=text))
        run(tools/'mutool','draw','-q','-r','200','-o',folder/'text.png',edited,'1')
        run(tools/'mutool','run',wrap,folder/'text.png',folder/(name+'.pdf'))
        assert not run(tools/'mutool','draw','-F','txt',folder/(name+'.pdf')).strip()

def verify(udid):
    data = Path(sim('get_app_container',udid,bundle,'data'))/'Documents'
    with tempfile.TemporaryDirectory(dir=data) as wd:
        folder=Path(wd)/'probe'
        folder.mkdir(mode=0o700)
        run(tools/'mutool','run','tests/fixtures.js',folder/'sample.pdf')
        chinese_scans(folder)
        # A reproducible uncompressed 360 dpi chart. No personal documents.
        make=folder/'chart.js'
        make.write_text("""var doc=new PDFDocument(),img=doc.addImage(new Image(scriptArgs[0]));
doc.insertPage(-1,doc.addPage([0,0,288,360],0,{XObject:{Im:img}},'q 288 0 0 360 0 0 cm /Im Do Q'));
doc.save(scriptArgs[1],'decompress');""")
        run(tools/'mutool','draw','-o',folder/'chart.png','-r','190',folder/'sample.pdf','1')
        run(tools/'mutool','run',make,folder/'chart.png',folder/'scan.pdf')
        run(tools/'mutool','run','tests/conversion-fixtures.js',folder,folder/'chart.png')
        header=bytearray(512)
        header[:3]=b"CAJ"
        struct.pack_into("<II",header,16,3,32)
        struct.pack_into("<I",header,32,512)
        (folder/'sample.caj').write_bytes(header+(folder/'sample.pdf').read_bytes())
        (folder/'bad.caj').write_bytes(b"CAJ")
        make.write_text('new Image(scriptArgs[0]).toPixmap().saveAsJPEG(scriptArgs[1],90);')
        run(tools/'mutool','run',make,folder/'chart.png',folder/'chart.jpg')
        jpeg=(folder/'chart.jpg').read_bytes()
        hn=bytearray(1024)
        hn[0]=200
        struct.pack_into("<I",hn,8,2)
        for i in range(2):
            struct.pack_into("<IIH",hn,80+20*i,len(hn),0,1)
            hn.extend(struct.pack("<III",1+i,len(hn)+12,len(jpeg))+jpeg)
        (folder/'sample.hn').write_bytes(hn)
        (folder/'bad.hn').write_bytes(hn[:-20])
        original=(folder/'sample.pdf').read_bytes()
        cmd=['cargo','test','--locked','--manifest-path','src-tauri/Cargo.toml','--bin','bpdf',
             'iphone_interop','--','--ignored']
        with sp.Popen(cmd,env=dict(os.environ,BPDF_SIMULATOR_PROBE=str(folder))) as desktop:
            try:
                wait(folder,'desktop',desktop)
                sim('launch','--terminate-running-process',udid,bundle,
                    env=dict(os.environ,SIMCTL_CHILD_BPDF_PROBE='1',SIMCTL_CHILD_BPDF_DIR=Path(wd).name))
                wait(folder,'passed.json',desktop)
                assert desktop.wait(timeout=15)==0
                assert (folder/'sample.pdf').read_bytes()==original
                for k in ["resize","watermark","removed"]:
                    run(tools/'mutool','draw','-q','-r','44','-o',out/(k+'.png'),folder/(k+'.pdf'),'1')
                inspect(folder)
                if options.ui:
                    fixtures=out/'fixtures'
                    fixtures.mkdir(exist_ok=True)
                    for src in ['sample.pdf','sample.caj','to_txt.txt','to_epub.epub','chart.png','chart.jpg','to_docx.docx','to_pptx.pptx','to_xlsx.xlsx']:
                        shutil.copyfile(folder/src,fixtures/('bpdf-ui-sample'+Path(src).suffix))
                    for name in ['scan','watermark','scanned','Hans','Hant','note']:
                        shutil.copyfile(folder/(name+'.pdf'),fixtures/('bpdf-ui-'+name+'.pdf'))
                report={'simulator':'iPhone 17 Pro','checks':json.loads((folder/'passed.json').read_text()),
                        'independent_output_checks':True,'original_unchanged':True}
                (out/'verified.json').write_text(json.dumps(report,indent=2))
                print(report)
            finally:
                if desktop.poll() is None:
                    desktop.terminate()


devices=json.loads(sim('list','devices','-j'))['devices']
targets=[d['udid'] for group in devices.values() for d in group
         if d['state']=='Booted' and d['name']=='BPDF · iPhone 17 Pro'
         and d['deviceTypeIdentifier'].endswith('.iPhone-17-Pro')]
if len(targets)!=1:
    raise SystemExit('Boot only the dedicated BPDF · iPhone 17 Pro simulator first')
device=targets[0]
sim('install',device,build())
if options.verify or options.ui:
    verify(device)
if options.ui:
    sample=Path(sim('get_app_container',device,bundle,'data'))/'tmp/bpdf-ui-sample.pdf'
    generated=[]
    try:
        fixtures=['sample.'+ext for ext in ['jpg','pdf','caj','txt','epub','png','docx','pptx','xlsx']]+['scan.pdf','watermark.pdf','scanned.pdf','note.pdf']
        for fixture in fixtures:
            f=out/'fixtures'/('bpdf-ui-'+fixture)
            target=sample.with_name(f.name)
            # A stopped XCTest can leave a previous generated copy in this
            # lab's tmp folder. Do not follow links or use a wildcard.
            if target.is_file() and not target.is_symlink():
                target.unlink()
            with target.open('xb') as fd:
                generated.append(target)
                fd.write(f.read_bytes())
        sp.run(['xcodebuild','test','-project','mobile/ui-tests/BPDFChecks.xcodeproj',
                '-scheme','BPDFChecks','-destination','platform=iOS Simulator,id='+device,
                '-derivedDataPath',out/'DerivedData','-parallel-testing-enabled','NO'],check=True)
    finally:
        for path in generated:path.unlink(missing_ok=True)
print(sim('launch','--terminate-running-process',device,bundle))
