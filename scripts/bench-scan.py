"""Compare editable OCR on eight unique scans and on two alternating scans."""
from pathlib import Path
import hashlib, importlib.util, json, os, re, subprocess

root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("bench",root/"scripts/benchmark-v1.py")
bench=importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)
bench.BASELINE="1.0.2"
bench.WORK=root/"work/scan-bench"
bench.WORK.mkdir(exist_ok=True)
tools=root/"src-tauri/resources/runtime/bin"
source=bench.WORK/"unique.pdf"
fixture=bench.WORK/"scan.js"
fixture.write_text("""
var src=new PDFDocument(), out=new PDFDocument();
var f=src.addSimpleFont(new Font("Helvetica"));
for(var i=0;i<8;i++){
 var text="BT /F 24 Tf 30 700 Td (BPDF Document "+(i+1)+") Tj 0 -40 Td (Approved for local review) Tj ET";
 src.insertPage(-1,src.addPage([0,0,595,842],0,{Font:{F:f}},text));
 var raster=src.loadPage(i).toPixmap([2,0,0,2,0,0],ColorSpace.DeviceRGB,false,true);
 var img=out.addImage(new Image(raster));
 out.insertPage(-1,out.addPage([0,0,595,842],0,{XObject:{Im:img}},"q 595 0 0 842 0 0 cm /Im Do Q"));
}
out.save(scriptArgs[0],"compress");
""")
subprocess.run([tools/"mutool","run",fixture,source],check=True)
repeat=bench.WORK/"alternating.pdf"
subprocess.run([tools/"qpdf","--empty","--pages",source,"1,2,1,2,1,2,1,2","--",repeat],check=True)
for name in ["baseline","candidate"]:
    tree=bench.build_tree(name,"v1_benchmark")
    for pdf in [source,repeat]:
        env=dict(os.environ,BPDF_MUPDF_ROOT=str(bench.MUPDF),BPDF_MUPDF_LIB=str(bench.MUPDF/"build/host-ocr"),
                 TESSDATA_PREFIX=str(root/"src-tauri/resources/runtime/tessdata"),BPDF_SCAN_TEST=str(pdf))
        before=hashlib.sha256(pdf.read_bytes()).hexdigest()
        log=subprocess.check_output(["cargo","test","--locked","--release","--manifest-path","mobile/Cargo.toml",
            "--test","v1_benchmark","scan_export","--","--ignored","--nocapture"],cwd=tree,env=env,text=True)
        assert hashlib.sha256(pdf.read_bytes()).hexdigest()==before
        print(name,pdf.stem,re.search('SCAN .*',log).group(),flush=True)
