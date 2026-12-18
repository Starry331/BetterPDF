// Word uses twentieths of a point for paragraphs, EMUs for drawing anchors.
// Keep real runs, group fragments on one baseline, then re-create gaps with
// tab stops and paragraph spacing. Each source page has its own section.
use super::{
    add, color, fs, image_bytes, list, n, rel, rels, s, types, xml, Path, Value, ZipWriter,
};

fn twips(v: f64) -> i32 {
    (20. * v).round() as i32
}
fn left(line: &Value) -> f64 {
    n(&line["rect"][0])
}
fn top(line: &Value) -> f64 {
    n(&line["rect"][1])
}
fn baseline(line: &Value) -> f64 {
    n(&line["rect"][3]) - n(&line["size"]) * 0.2
}
fn run(line: &Value) -> String {
    let size = (n(&line["size"]) * 2.).round().clamp(4., 800.) as u32;
    let font = s(line, "font");
    let font = font.split_once('+').map_or(font, |(_, f)| f);
    let lower = font.to_lowercase();
    let bold = if lower.contains("bold") || line["bold"] == true {
        "<w:b/>"
    } else {
        ""
    };
    let italic = if lower.contains("italic") || lower.contains("oblique") || line["italic"] == true
    {
        "<w:i/>"
    } else {
        ""
    };
    let font = xml(match font {
        "" | "Helvetica" | "Helvetica-Bold" | "Helvetica-Oblique" | "Helvetica-BoldOblique" => {
            "Arial"
        }
        "Times-Roman" => "Times New Roman",
        f => f,
    });
    let color = color(line);
    let text = xml(s(line, "text"));
    format!(
        r#"<w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:eastAsia="{font}"/>{bold}{italic}<w:color w:val="{color}"/><w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
    )
}

fn rows(page: &Value) -> Vec<Vec<&Value>> {
    let mut lines: Vec<_> = list(page, "lines")
        .iter()
        .filter(|l| !s(l, "text").is_empty())
        .collect();
    lines.sort_by(|a, b| baseline(a).total_cmp(&baseline(b)));
    let mut out: Vec<Vec<&Value>> = vec![];
    for line in lines {
        if let Some(row) = out.last_mut() {
            let tolerance = (n(&line["size"]) * 0.32).clamp(2.5, 6.);
            if (baseline(row[0]) - baseline(line)).abs() < tolerance {
                row.push(line);
                continue;
            }
        }
        out.push(vec![line]);
    }
    for row in &mut out {
        row.sort_by(|a, b| left(a).total_cmp(&left(b)));
    }
    if out.is_empty() {
        out.push(vec![])
    }
    out
}

// Recognise short cells on repeated left edges. Don't turn columns of prose,
// two adjacent style runs or a heading with a page number into a table.
fn table_len(rows: &[Vec<&Value>]) -> usize {
    let first = &rows[0];
    if !(2..=32).contains(&first.len()) {
        return 0;
    }
    let mut count = 0;
    let mut numeric = false;
    for row in rows {
        if row.len() != first.len()
            || row
                .iter()
                .zip(first)
                .any(|(a, b)| (left(a) - left(b)).abs() > 6.0 || s(a, "text").chars().count() > 64)
            || row
                .windows(2)
                .any(|p| left(p[1]) - n(&p[0]["rect"][2]) < 5.0)
        {
            break;
        }
        if count > 0 {
            let step = top(row[0]) - top(rows[count - 1][0]);
            if step < 5.0 || step > n(&row[0]["size"]).max(12.) * 4. {
                break;
            }
        }
        numeric |= row
            .iter()
            .skip(1)
            .any(|cell| s(cell, "text").trim().parse::<f64>().is_ok());
        count += 1;
    }
    if count >= 3 && (numeric || first.len() >= 3) {
        count
    } else {
        0
    }
}

fn word_table(
    body: &mut String,
    rows: &[Vec<&Value>],
    indent: i32,
    right: i32,
    oy: f64,
    start: i32,
    available: i32,
) -> i32 {
    let first = &rows[0];
    let mut widths: Vec<i32> = first
        .windows(2)
        .map(|pair| twips(left(pair[1]) - left(pair[0])))
        .collect();
    let last = right - indent - widths.iter().sum::<i32>();
    if last < 100 {
        return 0;
    }
    widths.push(last);
    let total = right - indent;
    *body += &format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{total}" w:type="dxa"/><w:tblInd w:w="{indent}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#
    );
    for width in &widths {
        *body += &format!(r#"<w:gridCol w:w="{width}"/>"#);
    }
    *body += "</w:tblGrid>";
    let mut cursor = start;
    for (index, row) in rows.iter().enumerate() {
        let line = row
            .iter()
            .map(|l| twips(n(&l["size"]) * 1.22))
            .max()
            .unwrap_or(240)
            .max(80);
        let end = rows.get(index + 1).map_or(cursor + line, |next| {
            next.iter()
                .map(|l| twips(top(l) - oy))
                .min()
                .unwrap_or(cursor + line)
        });
        let height = (end.min(available) - cursor).max(40);
        let spacing = line.min(height);
        *body += &format!(
            r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{height}" w:hRule="atLeast"/></w:trPr>"#
        );
        for (cell, width) in row.iter().zip(&widths) {
            *body += &format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:snapToGrid w:val="0"/><w:spacing w:before="0" w:after="0" w:line="{spacing}" w:lineRule="exact"/></w:pPr>{}</w:p></w:tc>"#,
                run(cell)
            );
        }
        *body += "</w:tr>";
        cursor += height;
    }
    *body += "</w:tbl>";
    cursor
}

pub fn docx(v: &Value, path: &Path) -> Result<(), String> {
    let mut z = ZipWriter::new(fs::File::create(path).map_err(|e| e.to_string())?);
    add(
        &mut z,
        "[Content_Types].xml",
        types(&[("word/document.xml", "wordprocessingml.document.main+xml")]),
    )?;
    add(
        &mut z,
        "_rels/.rels",
        rels(&rel("rId1", "officeDocument", "word/document.xml")),
    )?;
    let mut body = String::new();
    let mut relationships = String::new();
    let mut image_id = 1;
    let pages = list(v, "pages");
    for (pi, p) in pages.iter().enumerate() {
        let b = &p["bounds"];
        let (ox, oy) = (n(&b[0]), n(&b[1]));
        let w = twips(n(&b[2]) - ox).clamp(1440, 31680);
        let h = twips(n(&b[3]) - oy).clamp(1440, 31680);
        let orientation = if w > h { "landscape" } else { "portrait" };
        let rows = rows(p);
        let row_y = |row: &Vec<&Value>| {
            row.iter()
                .map(|l| twips(top(l) - oy))
                .min()
                .unwrap_or(0)
                .max(0)
        };
        let margin = row_y(&rows[0]).min(h - 360);
        let section = format!(
            r#"<w:sectPr><w:type w:val="nextPage"/><w:pgSz w:w="{w}" w:h="{h}" w:orient="{orientation}"/><w:pgMar w:top="{margin}" w:right="0" w:bottom="0" w:left="0" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr>"#
        );
        let mut drawings = String::new();
        for im in list(p, "images") {
            let id = image_id;
            image_id += 1;
            let rect = &im["rect"];
            let x = ((n(&rect[0]) - ox) * 12700.).round() as i64;
            let y = ((n(&rect[1]) - oy) * 12700.).round() as i64;
            let cx = ((n(&rect[2]) - n(&rect[0])).max(1.) * 12700.) as i64;
            let cy = ((n(&rect[3]) - n(&rect[1])).max(1.) * 12700.) as i64;
            add(
                &mut z,
                &format!("word/media/image{id}.png"),
                image_bytes(im)?,
            )?;
            relationships += &rel(
                &format!("image{id}"),
                "image",
                &format!("media/image{id}.png"),
            );
            drawings += &format!(
                r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{id}" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{x}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{y}</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:wrapNone/><wp:docPr id="{id}" name="Image {id}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="Image {id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="image{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
            );
        }
        let mut cursor = margin;
        let mut consumed = 0;
        for (ri, row) in rows.iter().enumerate() {
            if ri < consumed {
                continue;
            }
            let indent = row
                .first()
                .map_or(0, |l| twips(left(l) - ox).clamp(0, w - 50));
            let start = row_y(row).max(cursor);
            let gap = start - cursor;
            let count = table_len(&rows[ri..]);
            if count > 0 && twips(left(row.last().unwrap()) - ox) < w - 100 {
                // The spacer also owns any floating images on a table-first page.
                let spacer = gap.max(20);
                if gap > 0 || !drawings.is_empty() {
                    body += &format!(
                        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{spacer}" w:lineRule="exact"/></w:pPr>{drawings}</w:p>"#
                    );
                    drawings.clear();
                }
                consumed = ri + count;
                let limit = rows.get(consumed).map_or(h - 40, row_y);
                cursor = word_table(&mut body, &rows[ri..consumed], indent, w, oy, start, limit);
                if consumed == rows.len() {
                    let end = if pi + 1 < pages.len() {
                        section.as_str()
                    } else {
                        ""
                    };
                    body += &format!(
                        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{end}</w:pPr></w:p>"#
                    );
                }
                continue;
            }
            let available = rows.get(ri + 1).map_or(h - 20, row_y) - start;
            let height = row
                .iter()
                .map(|l| twips(n(&l["size"]) * 1.22))
                .max()
                .unwrap_or(120)
                .min(available)
                .max(20);
            cursor = start + height;
            let mut tabs = String::new();
            let mut runs = String::new();
            for (idx, l) in row.iter().enumerate() {
                if idx > 0 {
                    let delta = left(l) - n(&row[idx - 1]["rect"][2]);
                    if delta > n(&l["size"]) * 0.65 {
                        let pos = twips(left(l) - ox).clamp(0, w);
                        tabs += &format!(r#"<w:tab w:val="left" w:pos="{pos}"/>"#);
                        runs += "<w:r><w:tab/></w:r>";
                    } else if delta > 1. {
                        runs += r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#;
                    }
                }
                runs += &run(l);
            }
            let end = if pi + 1 < pages.len() && ri + 1 == rows.len() {
                section.as_str()
            } else {
                ""
            };
            body += &format!(
                r#"<w:p><w:pPr><w:widowControl w:val="0"/><w:tabs>{tabs}</w:tabs><w:snapToGrid w:val="0"/><w:spacing w:before="{gap}" w:after="0" w:line="{height}" w:lineRule="exact"/><w:ind w:left="{indent}"/>{end}</w:pPr>{drawings}{runs}</w:p>"#
            );
            drawings.clear();
        }
        if pi + 1 == pages.len() {
            body += &section;
        }
    }
    add(
        &mut z,
        "word/document.xml",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{body}</w:body></w:document>"#
        ),
    )?;
    add(&mut z, "word/_rels/document.xml.rels", rels(&relationships))?;
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}
