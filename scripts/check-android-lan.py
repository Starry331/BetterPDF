#!/usr/bin/env python3
"""Exercise both roles with the installed Android APK and the desktop test client.
Uses an emulator-only loopback relay. Never print bearer credentials."""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess as sp
import sys
import tempfile
import time

root=Path(__file__).resolve().parents[1]
os.chdir(root)
parser=argparse.ArgumentParser()
parser.add_argument("serial")
serial=parser.parse_args().serial
if not re.fullmatch(r"emulator-\d+",serial):
    sys.exit("Run on a dedicated synthetic-test emulator")
adb=[Path(os.environ.get('ANDROID_HOME',root/'work/android/sdk'))/'platform-tools/adb','-s',serial]

def device(*args):
    return sp.check_output([*adb,*args],text=True,timeout=40).strip()

def invitation(value):
    prefix='bpdf-lan:'
    if len(value)>16384 or not value.startswith(prefix):
        raise RuntimeError('Missing invitation')
    data=json.loads(base64.urlsafe_b64decode(value[len(prefix):]+'==='))
    host,port=data['address'].split(':')
    if host!='127.0.0.1' or not 1024<=int(port)<=65535:
        raise RuntimeError('Unexpected loopback endpoint')
    return prefix,data,port

def relay(value,mode,links):
    prefix,data,remote=invitation(value)
    port=int(device(mode,'tcp:0','tcp:'+remote))
    links.append((mode,'tcp:'+str(port)))
    data['address']='127.0.0.1:'+str(port)
    return prefix+base64.urlsafe_b64encode(json.dumps(data).encode()).decode().rstrip('=')

def wait(folder,file,parent,child=None):
    for _ in range(600):
        if (folder/file).is_file():
            return
        if parent.poll() is not None or (child and child.poll() is not None):
            break
        time.sleep(.1)
    raise RuntimeError('No confirmation at '+file)

sp.run([sys.executable,'scripts/android-apk.py','--checks'],check=True)
device('install','-r',root/'work/android/test/checks.apk')
with tempfile.TemporaryDirectory() as wd,socket.socket() as control:
    folder=Path(wd)
    shutil.copyfile(root/'work/mobile-build/fixtures/bpdf-ui-sample.pdf',folder/'sample.pdf')
    control.bind(('127.0.0.1',0))
    control.listen(1)
    control.settimeout(15)
    links=[]
    child=None
    parent=sp.Popen(['cargo','test','--locked','--manifest-path','src-tauri/Cargo.toml','--bin','bpdf','iphone_interop','--','--ignored'],
        env=dict(os.environ,BPDF_SIMULATOR_PROBE=wd))
    try:
        wait(folder,'desktop',parent)
        control_port=int(device('reverse','tcp:0','tcp:'+str(control.getsockname()[1])))
        links.append(('reverse','tcp:'+str(control_port)))
        child=sp.Popen([*adb,'shell','am','instrument','-w','-e','control',str(control_port),'org.bpdf.mobile.checks/.Peer'],stdout=sp.PIPE,text=True)
        with control.accept()[0] as conn:
            conn.settimeout(25)
            conn.sendall((relay((folder/'desktop').read_text(),'reverse',links)+'\n').encode())
            code=conn.makefile('rb').readline(16385).decode().strip()
            if not code:
                report=child.communicate(timeout=15)[0]
                stage=re.search(r'failedStage=([a-zA-Z ]+)',report)
                raise RuntimeError('Android stopped before hosting at '+(stage[1] if stage else 'instrumentation'))
            response=relay(code,'forward',links)
            (folder/'in.tmp').write_text(response)
            (folder/'in.tmp').rename(folder/'mobile')
            wait(folder,'confirmed',parent,child)
            conn.sendall(b'confirmed\n')
        report=child.communicate(timeout=15)[0]
        if parent.wait(timeout=10)!=0 or 'roles=verified' not in report or 'INSTRUMENTATION_CODE: -1' not in report:
            stage=re.search(r'failedStage=([a-zA-Z ]+)',report)
            raise RuntimeError('Peer validation failed at '+(stage[1] if stage else 'instrumentation'))
        print('PASS Android and Mac each hosted, added and received an annotation over emulator loopback')
    finally:
        for proc in (parent,child):
            if proc and proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)
        for mode,port in reversed(links):
            sp.run([*adb,mode,'--remove',port],timeout=8)
