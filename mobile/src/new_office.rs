//! Minimal, standards-based OPC documents for the native editors.
use std::{fs::File, io::Write, path::Path};
use zip::{write::SimpleFileOptions, ZipWriter};

fn part(zip: &mut ZipWriter<File>, name: &str, xml: &str) -> Result<(), String> {
    zip.start_file(name, SimpleFileOptions::default())
        .map_err(|_| "无法创建文档部件")?;
    zip.write_all(xml.as_bytes())
        .map_err(|_| "写入新文档失败".into())
}

pub fn create(path: &Path, ext: &str) -> Result<(), String> {
    let (main, kind, sheet_types) = match ext {
        "docx" => ("word/document.xml", "wordprocessingml.document", ""),
        "xlsx" => (
            "xl/workbook.xml",
            "spreadsheetml.sheet",
            r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
        ),
        _ => return Err("不支持此文档类型".into()),
    };
    let mut zip = ZipWriter::new(File::create(path).map_err(|_| "无法创建新文档")?);
    part(
        &mut zip,
        "[Content_Types].xml",
        &format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{main}" ContentType="application/vnd.openxmlformats-officedocument.{kind}.main+xml"/>{sheet_types}</Types>"#
        ),
    )?;
    part(
        &mut zip,
        "_rels/.rels",
        &format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="{main}"/></Relationships>"#
        ),
    )?;
    if ext == "docx" {
        part(
            &mut zip,
            main,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t xml:space="preserve"></w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#,
        )?;
    } else {
        part(
            &mut zip,
            main,
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets><calcPr fullCalcOnLoad="1"/></workbook>"#,
        )?;
        part(
            &mut zip,
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        )?;
        part(
            &mut zip,
            "xl/worksheets/sheet1.xml",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t></t></is></c></row></sheetData></worksheet>"#,
        )?;
    }
    zip.finish()
        .map_err(|_| "无法完成文档")?
        .sync_all()
        .map_err(|_| "新文档保存失败".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office;
    #[test]
    fn blank_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        for ext in ["docx", "xlsx"] {
            let src = dir.path().join(format!("empty.{ext}"));
            let dst = dir.path().join(format!("filled.{ext}"));
            create(&src, ext).unwrap();
            let start = office::page(&src, 0, "", "").unwrap();
            assert_eq!(start.items.len(), 1);
            office::edit(&src, &dst, 0, "第一行", "text", &serde_json::json!({})).unwrap();
            assert_eq!(
                office::page(&dst, 0, "", "").unwrap().items[0].text,
                "第一行"
            );
        }
    }
}
