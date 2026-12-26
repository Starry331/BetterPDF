"""Read actual mobile OCR exports independently of the app's search implementation."""
import xml.etree.ElementTree as ET
from zipfile import ZipFile


def verify_ocr(folder, tools, run):
    for name, expected in (("png", "Notebook"), ("jpg", "Notebook"), ("auto", "繁體中文文字識別測試")):
        image = folder / f"{name}-ocr.pdf"
        run(tools / "qpdf", "--check", image)
        text = run(tools / "mutool", "draw", "-F", "txt", image)
        assert expected in "".join(text.split()), (name, text)
        print("Searchable mobile OCR passed", name)
    for script, expected in (("Hans", "中文文字识别测试"), ("Hant", "繁體中文文字識別測試")):
        pdf = folder / f"{script}-ocr.pdf"
        run(tools / "qpdf", "--check", pdf)
        assert run(tools / "qpdf", "--show-npages", pdf).strip() == "1"
        text = run(tools / "mutool", "draw", "-F", "txt", pdf)
        assert expected in "".join(text.split()), (script, text)
        with ZipFile(folder / f"{script}.docx") as book:
            body = ET.fromstring(book.read("word/document.xml"))
            text = "".join(body.itertext())
            assert expected in text, (script, text)
        print("Mobile OCR searchable PDF and editable DOCX passed", script)
