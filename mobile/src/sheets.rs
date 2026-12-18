// Convert the same bounded cells that are displayed by the editor, including
// inline strings. Only our own markup is passed to the reflow engine.
use crate::office;
use bpdf_core::{cancelled, Cancel};
use std::{collections::BTreeMap, fs, path::Path};

fn address(s: &str) -> Result<(u32, u32), String> {
    let n = s.bytes().take_while(u8::is_ascii_uppercase).count();
    if !(1..=3).contains(&n) {
        return Err("无效的单元格地址".into());
    }
    let x = s[..n]
        .bytes()
        .fold(0u32, |a, c| a * 26 + u32::from(c - b'A') + 1);
    let y = s[n..].parse::<u32>().map_err(|_| "无效的行号")?;
    if x > 16384 || !(1..=1048576).contains(&y) {
        return Err("单元格地址超出范围".into());
    }
    Ok((x - 1, y))
}
fn column(mut x: u32) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, char::from(b'A' + (x % 26) as u8));
        if x < 26 {
            return s;
        }
        x = x / 26 - 1;
    }
}
pub fn render(input: &Path, output: &Path, stop: &Cancel) -> Result<(), String> {
    let book = office::page(input, 0, "", "")?;
    let items = if book.total == book.items.len() {
        book.items
    } else {
        office::items(input)?
    };
    let mut tables = BTreeMap::new();
    for cell in &items {
        cancelled(stop)?;
        if cell.text.is_empty() {
            continue;
        }
        let (x, y) = address(&cell.label)?;
        let group = tables
            .entry(cell.part.as_str())
            .or_insert_with(BTreeMap::new)
            .entry(x / 5)
            .or_insert_with(BTreeMap::new);
        let row = group.entry(y).or_insert([""; 5]);
        let slot = &mut row[(x % 5) as usize];
        if !slot.is_empty() {
            return Err("表格中有重复的单元格地址".into());
        }
        *slot = &cell.text;
    }
    if tables.is_empty() {
        return Err("表格中没有可导出的内容".into());
    }
    let mut html=String::from("<html><head><meta charset='utf-8'><style>table{border-collapse:collapse;width:100%;font-size:10pt}td,th{border:1px solid #ccc;padding:4pt}th{background:#eee}h2{font-size:13pt}</style></head><body>");
    for part in &book.parts {
        let Some(groups) = tables.get(part.as_str()) else {
            continue;
        };
        for (panel, rows) in groups {
            cancelled(stop)?;
            let label = book.labels.get(part).unwrap_or(part);
            html.push_str(&format!(
                "<h2>{}</h2><table><tr><th>#</th>",
                quick_xml::escape::escape(label)
            ));
            for x in 0..5 {
                html.push_str(&format!("<th>{}</th>", column(panel * 5 + x)))
            }
            html.push_str("</tr>");
            for (y, row) in rows {
                html.push_str(&format!("<tr><th>{y}</th>"));
                for value in row {
                    html.push_str("<td>");
                    html.push_str(&quick_xml::escape::escape(*value));
                    html.push_str("</td>");
                }
                html.push_str("</tr>");
                if html.len() > 32 * 1024 * 1024 {
                    return Err("表格超过移动端排版上限".into());
                }
            }
            html.push_str("</table>");
        }
    }
    html.push_str("</body></html>");
    fs::write(output, html).map_err(|_| "无法创建表格预览".into())
}
#[test]
fn sheet_addresses_are_bounded() {
    for a in ["A1", "Z2", "AA100", "XFD1048576"] {
        let (x, y) = address(a).unwrap();
        assert_eq!(format!("{}{y}", column(x)), a);
    }
    for a in ["XFE2", "A0", "1", "XFD1048577", "Z", "📝1"] {
        assert!(address(a).is_err());
    }
}

pub fn slides(
    input: &Path,
    output: &Path,
    stop: &Cancel,
) -> Result<Vec<std::path::PathBuf>, String> {
    let book = office::page(input, 0, "", "")?;
    if book.parts.len() > 2000 {
        return Err("幻灯片过多".into());
    }
    let items = if book.total == book.items.len() {
        book.items
    } else {
        office::items(input)?
    };
    let mut slides = BTreeMap::new();
    for item in &items {
        if !item.text.trim().is_empty() {
            slides
                .entry(item.part.as_str())
                .or_insert_with(Vec::new)
                .push(item.text.as_str());
        }
    }
    let mut pages = Vec::new();
    let mut bytes = 0;
    for (index, part) in book.parts.iter().enumerate() {
        cancelled(stop)?;
        let texts = slides
            .get(part.as_str())
            .ok_or("含纯图片或空白幻灯片，请使用桌面版以保留版面")?;
        let mut html=String::from("<html><head><meta charset='utf-8'><style>p{margin:0.4em 0}h2{font-size:17pt;color:#254261}</style></head><body>");
        html.push_str(&format!("<h2>{}</h2>", quick_xml::escape::escape(texts[0])));
        for text in &texts[1..] {
            html.push_str("<p>");
            html.push_str(&quick_xml::escape::escape(*text));
            html.push_str("</p>");
        }
        bytes += html.len();
        if bytes > 32 * 1024 * 1024 {
            return Err("幻灯片超过移动端排版上限".into());
        }
        html.push_str("</body></html>");
        let file = output.join(format!("slide-{index}.html"));
        fs::write(&file, html).map_err(|_| "无法创建幻灯片预览")?;
        pages.push(file);
    }
    Ok(pages)
}
