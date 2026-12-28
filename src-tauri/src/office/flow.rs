// SPDX-License-Identifier: AGPL-3.0-only
//! Edit neighbouring plain Word paragraphs in a single package transaction.
//! Never flatten rich text, jump table cells or move formatting between lines.
use super::{err, escaped, spans, Event, Item, Reader};

type Span = (usize, usize, String);

pub(super) fn groups(xml: &str, texts: &[Span]) -> Result<Vec<usize>, String> {
    let mut counts = vec![1; texts.len()];
    let mut next: Option<(usize,usize)> = None;
    for (start, end, _) in spans(xml, "p")?.into_iter().rev() {
        let i = texts.partition_point(|t| t.0 < start);
        let Some(t) = texts.get(i) else { continue };
        if t.1 > end
            || texts.get(i + 1).is_some_and(|u| u.0 < end)
            || xml[t.0..t.1].contains(['\n', '\r'])
            || !simple(&xml[start..end])?
        {
            next = None;
            continue;
        }
        if let Some((j, from)) = next {
            if i + 1 == j && end <= from && xml[end..from].trim().is_empty() {
                counts[i] = (1 + counts[j]).min(8);
            }
        }
        next = Some((i, start));
    }
    Ok(counts)
}

fn simple(xml: &str) -> Result<bool, String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event().map_err(err)? {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "drawing" | "object" | "tab" | "br" | "cr" | "fldChar" | "hyperlink"
                | "instrText" | "sectPr" | "del" | "ins" | "sdt" | "pict" => return Ok(false),
                _ => {}
            },
            Event::Eof => return Ok(true),
            _ => {}
        }
    }
}

pub(super) fn change(
    xml: &mut String,
    items: &[Item],
    count: usize,
    value: &str,
) -> Result<(), String> {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<_> = normalized.split('\n').collect();
    if !(2..=8).contains(&count)
        || lines.len() != count
        || count > items[0].flow
        || count > items.len()
    {
        return Err("Keep one line for each selected paragraph".into());
    }
    for (item, line) in items[..count].iter().zip(lines).rev() {
        if !item.editable || item.part != items[0].part || line.contains('\t') {
            return Err("Edit this paragraph individually".into());
        }
        if line == item.text {
            continue;
        }
        let mut r = Reader::from_str(&xml[item.start..item.end]);
        let name = match r.read_event().map_err(err)? {
            Event::Start(e) | Event::Empty(e) => e.name().as_ref().to_string(),
            _ => return Err("Invalid Word paragraph".into()),
        };
        xml.replace_range(
            item.start..item.end,
            &format!("<{name} xml:space=\"preserve\">{}</{name}>", escaped(line)),
        );
    }
    Ok(())
}
