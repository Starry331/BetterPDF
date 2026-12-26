// Shared by desktop workers and the in-process mobile engine.
// Tesseract returns top-left pixel coordinates. Keep the page origin and
// separate long gaps so independent table cells remain editable.
use super::{list, n, s};
use serde_json::{json, Value};

// Use exactly the same local models and resolution on both implementations.
// A language hint disambiguates glyphs shared by the two Chinese scripts.
pub fn models(language: &str) -> Result<&'static str, String> {
    match language {
        "auto" | "chi_sim+chi_tra+eng" => Ok("eng+chi_sim+chi_tra"),
        "chi_sim+eng" => Ok("chi_sim+eng"),
        "chi_tra+eng" => Ok("chi_tra+eng"),
        "eng" => Ok("eng"),
        _ => Err("Unsupported OCR language".into()),
    }
}
fn cjk(ch: char) -> bool {
    matches!(ch as u32,0x3000..=0x30ff|0x3400..=0x9fff|0xf900..=0xfaff|0xff01..=0xff65|0x20000..=0x323af)
}

pub fn needed(page: &Value) -> bool {
    !list(page, "lines")
        .iter()
        .any(|l| !s(l, "text").trim().is_empty())
}
pub fn scale(page: &Value, models: &str) -> Result<f64, String> {
    let b = &page["bounds"];
    let (w, h) = (n(&b[2]) - n(&b[0]), n(&b[3]) - n(&b[1]));
    if !(1.0..=14400.).contains(&w) || !(1.0..=14400.).contains(&h) {
        return Err("Page dimensions exceed OCR limits".into());
    }
    let target: f64 = if models == "chi_tra+eng" {
        200. / 72.
    } else {
        3.
    };
    Ok(target
        .min((8_000_000. / (w * h)).sqrt())
        .min(8192. / w.max(h)))
}

pub const MAX_TSV: usize = 4 * 1024 * 1024;

// Tesseract emits one level-1 row per page (including blank pages). Never
// shift text to the next page if a worker returned a truncated batch.
pub fn sections(tsv: &str, count: usize) -> Result<Vec<&str>, String> {
    let mut starts = Vec::with_capacity(count + 1);
    let mut offset = 0;
    for row in tsv.split_inclusive('\n') {
        if offset == 0 && row.starts_with("level\tpage_num\t") {
            offset += row.len();
            continue;
        }
        let mut fields = row.splitn(3, '\t');
        match fields.next() {
            Some("1") if starts.len() < count => starts.push(offset),
            Some("2" | "3" | "4" | "5") if !starts.is_empty() => (),
            _ => return Err("Invalid OCR page structure".into()),
        }
        if fields.next().and_then(|n| n.parse::<usize>().ok()) != Some(starts.len()) {
            return Err("Invalid OCR page sequence".into());
        }
        offset += row.len();
    }
    if starts.len() != count || !tsv.ends_with('\n') {
        return Err("Incomplete OCR output".into());
    }
    starts.push(offset);
    Ok(starts.windows(2).map(|w| &tsv[w[0]..w[1]]).collect())
}

pub fn apply(page: &mut Value, tsv: &str, scale: f64) -> Result<(), String> {
    let b = &page["bounds"];
    let (ox, oy) = (n(&b[0]), n(&b[1]));
    let mut runs: Vec<Value> = vec![];
    let mut last = None;
    let mut line_box = None;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Invalid OCR scale".into());
    }
    if tsv.len() > MAX_TSV {
        return Err("OCR page too large".into());
    }
    for row in tsv
        .lines()
        .filter(|r| r.starts_with("5\t") || r.starts_with("4\t"))
    {
        let mut fields = row.splitn(12, '\t');
        let mut c = [""; 12];
        for field in &mut c {
            *field = fields.next().ok_or("Invalid OCR row")?;
        }

        let num = |i: usize| c[i].parse::<u32>().map_err(|_| "Invalid OCR coordinate");
        let id = (num(2)?, num(3)?, num(4)?);
        let x = ox + num(6)? as f64 / scale;
        let y = oy + num(7)? as f64 / scale;
        let w = num(8)? as f64 / scale;
        let h = num(9)? as f64 / scale;
        if w == 0. || h == 0. || x + w > n(&b[2]) + 10. || y + h > n(&b[3]) + 10. {
            continue;
        }
        if c[0] == "4" {
            line_box = Some((id, y, h));
            continue;
        }
        let word = c[11].trim();
        if word.is_empty() {
            continue;
        }
        // A word box may include a descender, or even overlap the next CJK
        // token. Line bounds avoid different font sizes on one baseline.
        let (y, h) = match line_box {
            Some((line, top, height)) if line == id => (top, height),
            _ => (y, h),
        };
        if let Some(prev) = runs.last_mut() {
            let gap = x - n(&prev["rect"][2]);
            let adjacent_cjk =
                s(prev, "text").chars().next_back().is_some_and(cjk) && word.starts_with(cjk);
            if last == Some(id)
                && (adjacent_cjk || gap >= -h * 0.5)
                && gap < h.max(n(&prev["size"])) * 1.4
            {
                if let Value::String(t) = &mut prev["text"] {
                    if !adjacent_cjk {
                        t.push(' ')
                    }
                    t.push_str(word);
                }
                prev["rect"][1] = json!(y.min(n(&prev["rect"][1])));
                prev["rect"][2] = json!((x + w).max(n(&prev["rect"][2])));
                prev["rect"][3] = json!((y + h).max(n(&prev["rect"][3])));
                prev["size"] = json!((h * 1.12).max(n(&prev["size"])));
                continue;
            }
        }
        if runs.len() >= 10000 {
            return Err("Too many OCR regions".into());
        }
        runs.push(
            json!({"text":word,"font":"Arial","size":h*1.12,"rect":[x,y,x+w,y+h],"block":id.0}),
        );
        last = Some(id);
    }
    if !runs.is_empty() {
        // Normalise body text from short cells whose ink boxes (1 vs g) differ.
        let mut sizes: Vec<_> = runs.iter().map(|l| n(&l["size"])).collect();

        if sizes.len() >= 6 {
            let mid = sizes.len() / 2;
            let typical = *sizes.select_nth_unstable_by(mid, f64::total_cmp).1;
            for l in &mut runs {
                if (0.78..=1.27).contains(&(n(&l["size"]) / typical)) {
                    l["size"] = json!(typical);
                }
            }
        }
        // A scan backing an OCR layer would otherwise print every word twice.
        let area = (n(&b[2]) - ox) * (n(&b[3]) - oy);
        if let Some(images) = page["images"].as_array_mut() {
            images.retain(|im| {
                let r = &im["rect"];
                (n(&r[2]) - n(&r[0])) * (n(&r[3]) - n(&r[1])) < area * 0.75
            });
        }
        page["lines"] = Value::Array(runs);
    }
    page["ocr"] = json!(true);
    Ok(())
}
