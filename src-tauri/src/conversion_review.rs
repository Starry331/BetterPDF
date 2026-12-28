// SPDX-License-Identifier: AGPL-3.0-only
//! Read back only packages produced by our own writers. No Office preview
//! renderer is required. Never put excerpts in persistent task history.
use super::{list, n, s};
use serde_json::{json, Value};
use std::{fs::File, io::Read, path::Path};

fn xml(z: &mut zip::ZipArchive<File>, member: &str, budget: &mut usize) -> Option<String> {
    let file = z.by_name(member).ok()?;
    let size = usize::try_from(file.size()).ok()?;
    *budget = budget.checked_sub(size)?;
    let mut content = String::with_capacity(size);
    file.take(size as u64 + 1)
        .read_to_string(&mut content)
        .ok()?;
    (content.len() == size).then_some(content)
}
fn text_parts(xml: &str, word: bool) -> String {
    let mut text = String::new();
    for part in xml.split('<') {
        let Some((tag, value)) = part.split_once('>') else {
            continue;
        };
        let name = tag.split_ascii_whitespace().next().unwrap_or_default();
        if matches!(name, "w:t" | "t" | "v") {
            text.push_str(&quick_xml::escape::unescape(value).unwrap_or_else(|_| value.into()));
        } else if matches!(name, "/w:p" | "/row") {
            text.push('\n')
        } else if name == "w:tab/" || (!word && name == "/c") {
            text.push('\t')
        }
    }
    text
}
fn sections(content: &str) -> Vec<&str> {
    // Intermediate sections are attached to the last paragraph of the
    // preceding page. Its text follows the section properties.
    let mut remaining = content;
    let mut parts = vec![];
    while let Some(i) = remaining.find("</w:sectPr>") {
        let end = i + "</w:sectPr>".len();
        let tail = &remaining[end..];
        let k = if tail.starts_with("</w:pPr>") {
            end + tail.find("</w:p>").map(|p| p + 6).unwrap_or(0)
        } else {
            end
        };
        parts.push(&remaining[..k]);
        remaining = &remaining[k..];
    }
    parts
}
fn excerpt(text: &str) -> String {
    let mut it = text.trim().chars();
    let mut sample = it.by_ref().take(1000).collect::<String>();
    if it.next().is_some() {
        sample.push_str("…")
    }
    sample
}
fn normalized(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

pub(super) fn inspect(
    layout: &Value,
    kind: &str,
    path: &Path,
    warnings: &mut Vec<String>,
    report: &mut Vec<Value>,
) {
    if !matches!(kind, "to_docx" | "to_xlsx") {
        return;
    }
    let word = kind == "to_docx";
    let mut budget = 24 << 20;
    let Some(mut z) = File::open(path)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
    else {
        warnings.push("无法回读导出内容，请打开副本检查。".into());
        return;
    };
    let Some(root) = xml(
        &mut z,
        if word {
            "word/document.xml"
        } else {
            "xl/workbook.xml"
        },
        &mut budget,
    ) else {
        warnings.push("输出结构过大或无法读取，未完成自动比对。".into());
        return;
    };
    let pages = list(layout, "pages");
    let parts = if word { sections(&root) } else { vec![] };
    let mut sheets = std::collections::HashMap::new();
    if !word {
        for (id, tag) in root.split("<sheet name=\"Page ").skip(1).enumerate() {
            if let Some(number) = tag.split('"').next().and_then(|v| v.parse::<usize>().ok()) {
                sheets.insert(number, id + 1);
            }
        }
    }
    let mut count = 0;
    for (i, page) in pages.iter().enumerate() {
        let number = i + 1;
        let lines = list(page, "lines");
        let mut issues = Vec::new();
        if page["ocr"] == true {
            issues.push("扫描识别，请核对数字")
        }
        if super::scan::needed(page) {
            issues.push("无可靠文字")
        }
        let mid = (n(&page["bounds"][0]) + n(&page["bounds"][2])) / 2.;
        if mid > 0.
            && lines
                .iter()
                .filter(|l| n(&l["rect"][2]) < mid)
                .take(3)
                .count()
                == 3
            && lines
                .iter()
                .filter(|l| n(&l["rect"][0]) > mid)
                .take(3)
                .count()
                == 3
        {
            issues.push("可能为双栏或表格，请检查阅读顺序和列对齐");
        }
        let sheet;
        let output = if word {
            parts.get(i).copied()
        } else if let Some(id) = sheets.get(&number) {
            sheet = xml(&mut z, &format!("xl/worksheets/sheet{id}.xml"), &mut budget);
            if sheet.is_none() {
                issues.push("无法自动核对本页单元格")
            }
            sheet.as_deref()
        } else {
            issues.push("未导出本页，未检测到可靠的多列表格");
            None
        };
        let source = lines
            .iter()
            .map(|l| s(l, "text"))
            .collect::<Vec<_>>()
            .join("\n");
        let result = text_parts(output.unwrap_or(""), word);
        let images = list(page, "images").len();
        if word {
            if output.is_none() {
                issues.push("未找到对应的 Word 分节")
            }
            if images > output.unwrap_or("").matches("<w:drawing>").count() {
                issues.push("图片数量减少")
            }
            if normalized(&source) != normalized(&result) {
                issues.push("文字内容或顺序有变化")
            }
        } else {
            if images > 0 {
                issues.push("图片不写入单元格")
            }
            if let Some(cells) = output {
                let mut widths = cells
                    .split("<row ")
                    .skip(1)
                    .map(|row| row.matches("<c ").count());
                let first = widths.next();
                if widths.any(|w| Some(w) != first) {
                    issues.push("每行单元格数量不同，可能存在合并或错列")
                }
                if normalized(&source) != normalized(&result) {
                    issues.push("单元格顺序或数值格式有变化")
                }
            }
        }
        if !issues.is_empty() {
            count += 1;
            if count <= 30 {
                let reason = issues.join("、");
                warnings.push(format!("第 {number} 页 · {reason}"));
                if report.len() < 20 {
                    report.push(json!({"page":number,"reason":reason,"source":excerpt(&source),"output":excerpt(&result)}));
                }
            }
        }
    }
    if count > 0 {
        warnings.push(format!(
            "需核对 {count} 页。最多列出 30 页，提供前 20 项内容摘录。"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readback_retains_section_break_text_and_reveals_missing_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let mut pages = Vec::new();
        for i in 1..=3 {
            let mut lines = vec![];
            for (x, y, text) in [
                (10., 10., format!("Page {i} & A")),
                (110., 10., "B".into()),
                (10., 45., "12".into()),
                (110., 45., "16".into()),
            ] {
                if i == 2 && x > 100. {
                    continue;
                }
                lines.push(json!({"text":text,"rect":[x,y,x+80.,y+12.],"size":12,"dir":[1,0]}));
            }
            pages.push(json!({"bounds":[0,0,300,400],"ocr":true,"images":[],"lines":lines}));
        }
        let layout = json!({"pages":pages});
        for kind in ["to_docx", "to_xlsx"] {
            let mut report = vec![];
            super::super::export_checked(&layout, kind, &dir.path().join(kind), &mut report)
                .unwrap();
            assert_eq!(report.len(), 3);
            for (i, item) in report.iter().enumerate() {
                if kind == "to_xlsx" && i == 1 {
                    assert!(item["reason"].as_str().unwrap().contains("未导出"));
                } else {
                    assert!(
                        item["output"]
                            .as_str()
                            .unwrap()
                            .contains(&format!("Page {} & A", i + 1)),
                        "{item}"
                    );
                }
            }
        }
    }
}
