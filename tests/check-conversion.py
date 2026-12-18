"""Re-open actual output from the app/worker. No PDF text layer in the scan."""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
import zipfile

def check(file,case):
    fmt=file.suffix[1:]
    scan=case!='photo'
    if fmt in ('md','txt'):
        data=file.read_text(encoding='utf8')
        if scan: assert 'Notebook' in data, (case,fmt)
        if fmt=='md' and case!='scanned': assert 'data:image/png;base64,' in data
        return
    with zipfile.ZipFile(file) as z:
        assert z.testzip() is None
        for name in z.namelist():
            if name.endswith(('.xml','.rels','.xhtml','.opf')): ET.fromstring(z.read(name))
        if fmt=='xlsx':
            rows=ET.fromstring(z.read('xl/worksheets/sheet1.xml')).findall('.//{*}row')
            cells=next(row for row in rows if 'Notebook' in ''.join(row.itertext()))
            assert len(cells)>=3 and len(cells.findall('./{*}c/{*}v'))>=2
            return
        n=2 if case=='mixed' else 1
        member={'docx':'word/document.xml','pptx':f'ppt/slides/slide{n}.xml','epub':f'OEBPS/page{n}.xhtml'}[fmt]
        doc=ET.fromstring(z.read(member))
        if scan: assert 'Notebook' in ''.join(doc.itertext()),(case,fmt)
        media=[item for item in z.namelist() if item.endswith('.png')]
        assert len(media)=={'mixed':2,'photo':1,'scanned':0}[case],(case,fmt,media)
        for name in media: assert z.read(name).startswith(b'\x89PNG\r\n\x1a\n')
        if case=='mixed' and fmt=='docx':
            assert 'Chapter One' in ''.join(doc.itertext())
            assert b"336699" in z.read(member)
            sizes=doc.findall('.//{*}pgSz')
            def width(s):return next(v for k,v in s.attrib.items() if k.endswith('}w'))
            assert [width(s) for s in sizes]==['12800','11900','12800']
            assert len(doc.findall('.//{*}anchor'))==2
            pos=[int(e.text) for e in doc.findall('.//{*}posOffset')]
            assert pos==[68*12700,140*12700]*2,pos
        if scan and fmt=='docx':
            rows=doc.findall('.//{*}tbl/{*}tr')
            assert len(rows)>=3,'The table must survive as editable cells'
            notebook=next(row for row in rows if 'Notebook' in ''.join(row.itertext()))
            cells=[''.join(c.itertext()) for c in notebook.findall('./{*}tc')]
            assert len(cells)==3 and cells[1]=='3',cells
        if case=='mixed' and fmt=='pptx':
            assert 'Chapter One' in z.read('ppt/slides/slide1.xml').decode()
            assert 'ppt/slides/slide3.xml' in z.namelist()

if __name__=='__main__':check(Path(sys.argv[1]),sys.argv[2])
