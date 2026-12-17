#!/usr/bin/env python3
"""Mount the delivered DMG read-only; run all tools with its bundled runtime.
Both the CLI and the document workers must come from the mounted application.
"""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path
root=Path(__file__).resolve().parents[1];work=root/'work'
parser=argparse.ArgumentParser();parser.add_argument('--dmg',type=Path,default=root/'outputs/BetterPDF-latest-macOS-arm64.dmg');args=parser.parse_args();dmg=args.dmg.resolve()
node=shutil.which('node');assert node
with tempfile.TemporaryDirectory(prefix='mounted-dmg-',dir=work) as folder:
    mount=Path(folder)/'mount';mount.mkdir();attached=False
    try:
        subprocess.run(['hdiutil','attach','-readonly','-nobrowse','-mountpoint',str(mount),str(dmg)],check=True,capture_output=True);attached=True
        app=mount/'BPDF.app'
        visible={item.name for item in mount.iterdir() if not item.name.startswith('.')}
        if visible!={'BPDF.app','Applications'} or not app.is_dir() or app.is_symlink():
            raise RuntimeError('Installer should show only BPDF and Applications')
        if os.readlink(mount/'Applications')!='/Applications':
            raise RuntimeError('Incorrect Applications destination')
        for name in ['.DS_Store','.background.tiff','.Documentation/LICENSE']:
            if not (mount/name).is_file():
                raise RuntimeError(f'Missing drag-install resource: {name}')
        subprocess.run(['python3',str(root/'scripts/verify-bundle.py'),str(app),'--report',str(work/'dmg-bundle-verification.json')],check=True,capture_output=True)
        subprocess.run(['codesign','--verify','--strict',str(app)],check=True)
        cli=app/'Contents/MacOS/bpdf-cli'
        if not cli.is_file() or not cli.resolve().is_relative_to(app.resolve()):
            raise RuntimeError('Missing or external bundled CLI')
        env=dict(os.environ,BPDF_RESOURCES=str(app/'Contents/Resources/resources'),
                 BPDF_TEST_CLI=str(cli),PATH='/usr/bin:/bin:/usr/sbin:/sbin')
        for key in ('BPDF_TEST_FILTER','BPDF_TEST_LEGACY'):
            env.pop(key,None)
        checks=[]
        for suite in ['engine','office']:
            with (work/f'dmg-{suite}-tests.log').open('w') as log:
                run=subprocess.run([node,str(root/f'tests/{suite}.integration.mjs')],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=900)
            lines=(work/f'dmg-{suite}-tests.log').read_text().splitlines()
            passed=[line for line in lines if line.startswith('PASS ')]
            if suite=='engine':
                tools={line.split(':')[0] for line in passed if ': preview, cancellation, cleanup and existing destination' in line}
                complete=len(tools)==34 and 'PASS each tool in the UI has a successful execution' in lines
            else:
                complete=len(passed)>=18
            checks.append({'suite':suite,'passed':run.returncode==0 and complete,'successes':len(passed),'log':f'work/dmg-{suite}-tests.log'})
        report={'dmg':str(dmg),'scope':'All tool and Office integration fixtures use the read-only DMG runtime; minimal PATH; workers deny network. Not a clean macOS 14 installation or GUI soak test.','checks':checks}
        (work/'dmg-functional-results.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
        if not all(c['passed'] for c in checks):raise RuntimeError('Packaged integration failed; see logs')
    finally:
        if attached:subprocess.run(['hdiutil','detach',str(mount)],check=True,capture_output=True)
