use std::collections::{BTreeMap, HashMap};

use anyhow::{Result, anyhow, bail};
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};
use routine_core::workouts::{
    ParsedWorkoutBlock, ParsedWorkoutExercise, ParsedWorkoutProgram, ParsedWorkoutTemplate,
    WorkoutMethod, canonicalize_exercise_key, infer_is_weighted,
};

#[derive(Debug, Clone)]
struct TextSpan {
    x_min: f32,
    x_max: f32,
    y: f32,
    font_size: f32,
    text: String,
}

#[derive(Debug, Clone)]
struct TextLine {
    x_min: f32,
    x_max: f32,
    y: f32,
    text: String,
}

impl TextLine {
    fn cx(&self) -> f32 {
        (self.x_min + self.x_max) * 0.5
    }
}

#[derive(Debug, Clone)]
struct LinkAnnot {
    x_min: f32,
    y_min: f32,
    x_max: f32,
    y_max: f32,
    url: String,
}

impl LinkAnnot {
    fn cx(&self) -> f32 {
        (self.x_min + self.x_max) * 0.5
    }
    fn cy(&self) -> f32 {
        (self.y_min + self.y_max) * 0.5
    }
}

#[derive(Debug, Clone, Default)]
struct FontCMap {
    map_1byte: HashMap<u8, String>,
    map_2byte: HashMap<u16, String>,
    is_cid: bool,
}

impl FontCMap {
    fn decode(&self, bytes: &[u8]) -> String {
        if self.is_cid || (!self.map_2byte.is_empty() && bytes.len() >= 2 && bytes.len() % 2 == 0) {
            let mut out = String::new();
            let mut i = 0;
            let mut matched_any = false;
            while i + 1 < bytes.len() {
                let code = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
                if let Some(s) = self.map_2byte.get(&code) {
                    out.push_str(s);
                    matched_any = true;
                } else if let Some(s) = self.map_1byte.get(&bytes[i]) {
                    out.push_str(s);
                    matched_any = true;
                    i += 1;
                    continue;
                } else if code >= 0x20 && code <= 0xFF {
                    if let Some(ch) = decode_winansi_byte(code as u8) {
                        out.push(ch);
                    }
                }
                i += 2;
            }
            if matched_any {
                return out;
            }
        }

        if !self.map_1byte.is_empty() {
            let mut out = String::with_capacity(bytes.len());
            for &b in bytes {
                if let Some(s) = self.map_1byte.get(&b) {
                    out.push_str(s);
                } else if let Some(ch) = decode_winansi_byte(b) {
                    out.push(ch);
                }
            }
            return out;
        }

        decode_winansi_bytes(bytes)
    }
}

fn decode_winansi_byte(b: u8) -> Option<char> {
    match b {
        0x00..=0x1F => None,
        0x20..=0x7E => Some(b as char),
        0x80 => Some('€'),
        0x82 => Some('‚'),
        0x83 => Some('ƒ'),
        0x84 => Some('„'),
        0x85 => Some('…'),
        0x86 => Some('†'),
        0x87 => Some('‡'),
        0x88 => Some('ˆ'),
        0x89 => Some('‰'),
        0x8A => Some('Š'),
        0x8B => Some('‹'),
        0x8C => Some('Œ'),
        0x8E => Some('Ž'),
        0x91 => Some('‘'),
        0x92 => Some('’'),
        0x93 => Some('“'),
        0x94 => Some('”'),
        0x95 => Some('•'),
        0x96 => Some('–'),
        0x97 => Some('—'),
        0x98 => Some('˜'),
        0x99 => Some('™'),
        0x9A => Some('š'),
        0x9B => Some('›'),
        0x9C => Some('œ'),
        0x9E => Some('ž'),
        0x9F => Some('Ÿ'),
        0xA0..=0xFF => char::from_u32(b as u32),
        _ => None,
    }
}

fn decode_winansi_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let utf16: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&utf16);
    }
    bytes.iter().filter_map(|&b| decode_winansi_byte(b)).collect()
}

fn decode_utf16be_hex(hex_str: &str) -> String {
    let bytes: Vec<u8> = (0..hex_str.len())
        .step_by(2)
        .filter_map(|i| hex_str.get(i..i + 2).and_then(|s| u8::from_str_radix(s, 16).ok()))
        .collect();
    if bytes.len() == 1 {
        return decode_winansi_byte(bytes[0])
            .map(|c| c.to_string())
            .unwrap_or_default();
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn parse_hex_tokens(line: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        if let Some(end) = after.find('>') {
            tokens.push(after[..end].trim());
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    tokens
}

fn parse_tounicode_cmap(data: &[u8]) -> FontCMap {
    let text = String::from_utf8_lossy(data);
    let mut cmap = FontCMap::default();
    let mut mode = 0u8; // 1 = bfchar, 2 = bfrange

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.contains("beginbfchar") {
            mode = 1;
            continue;
        }
        if line.contains("endbfchar") || line.contains("endbfrange") {
            mode = 0;
            continue;
        }
        if line.contains("beginbfrange") {
            mode = 2;
            continue;
        }
        if mode == 1 {
            let toks = parse_hex_tokens(line);
            if toks.len() >= 2 {
                let src = toks[0];
                let dst = decode_utf16be_hex(toks[1]);
                if src.len() <= 2 {
                    if let Ok(code) = u8::from_str_radix(src, 16) {
                        cmap.map_1byte.insert(code, dst);
                    }
                } else if let Ok(code) = u16::from_str_radix(src, 16) {
                    cmap.is_cid = true;
                    cmap.map_2byte.insert(code, dst);
                }
            }
        } else if mode == 2 {
            let toks = parse_hex_tokens(line);
            if toks.len() >= 3 {
                let is_array = line.contains('[');
                let src_start = toks[0];
                let src_end = toks[1];
                if src_start.len() <= 2 {
                    if let (Ok(s), Ok(e)) = (
                        u8::from_str_radix(src_start, 16),
                        u8::from_str_radix(src_end, 16),
                    ) {
                        if is_array {
                            for (offset, dst_hex) in toks[2..].iter().enumerate() {
                                if let Some(code) = s.checked_add(offset as u8) {
                                    if code <= e {
                                        cmap.map_1byte.insert(code, decode_utf16be_hex(dst_hex));
                                    }
                                }
                            }
                        } else if let Ok(base) = u32::from_str_radix(toks[2], 16) {
                            for code in s..=e {
                                if let Some(ch) = char::from_u32(base + (code - s) as u32) {
                                    cmap.map_1byte.insert(code, ch.to_string());
                                }
                            }
                        }
                    }
                } else if let (Ok(s), Ok(e)) = (
                    u16::from_str_radix(src_start, 16),
                    u16::from_str_radix(src_end, 16),
                ) {
                    cmap.is_cid = true;
                    if is_array {
                        for (offset, dst_hex) in toks[2..].iter().enumerate() {
                            if let Some(code) = s.checked_add(offset as u16) {
                                if code <= e {
                                    cmap.map_2byte.insert(code, decode_utf16be_hex(dst_hex));
                                }
                            }
                        }
                    } else if let Ok(base) = u32::from_str_radix(toks[2], 16) {
                        let span_len = (e - s).min(512);
                        for offset in 0..=span_len {
                            let code = s + offset;
                            if let Some(ch) = char::from_u32(base + offset as u32) {
                                cmap.map_2byte.insert(code, ch.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    cmap
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn load_fonts_from_resources(doc: &Document, resources: &Dictionary) -> HashMap<String, FontCMap> {
    let mut fonts = HashMap::new();
    let Ok(font_obj) = resources.get(b"Font") else {
        return fonts;
    };
    let Some(font_dict) = resolve_dict(doc, font_obj) else {
        return fonts;
    };
    for (name_bytes, f_obj) in font_dict.iter() {
        let name = String::from_utf8_lossy(name_bytes).to_string();
        let Some(f_dict) = resolve_dict(doc, f_obj) else {
            continue;
        };
        let mut cmap = if let Ok(to_uni) = f_dict.get(b"ToUnicode") {
            let stream_opt = match to_uni {
                Object::Stream(s) => Some(s),
                Object::Reference(id) => doc.get_object(*id).ok().and_then(|o| o.as_stream().ok()),
                _ => None,
            };
            if let Some(stream) = stream_opt {
                let bytes = stream
                    .decompressed_content()
                    .unwrap_or_else(|_| stream.content.clone());
                parse_tounicode_cmap(&bytes)
            } else {
                FontCMap::default()
            }
        } else {
            FontCMap::default()
        };

        if let Ok(subtype) = f_dict.get(b"Subtype").and_then(|o| o.as_name()) {
            if subtype == b"Type0" {
                cmap.is_cid = true;
            }
        }
        fonts.insert(name, cmap);
    }
    fonts
}

fn mat_mul(m1: [f32; 6], m2: [f32; 6]) -> [f32; 6] {
    [
        m1[0] * m2[0] + m1[2] * m2[1],
        m1[1] * m2[0] + m1[3] * m2[1],
        m1[0] * m2[2] + m1[2] * m2[3],
        m1[1] * m2[2] + m1[3] * m2[3],
        m1[0] * m2[4] + m1[2] * m2[5] + m1[4],
        m1[1] * m2[4] + m1[3] * m2[5] + m1[5],
    ]
}

fn obj_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(v) => Some(*v),
        Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

fn extract_spans_from_stream(
    doc: &Document,
    content_bytes: &[u8],
    resources: &Dictionary,
    base_ctm: [f32; 6],
    depth: u8,
    out: &mut Vec<TextSpan>,
) {
    if depth > 4 {
        return;
    }
    let Ok(content) = Content::decode(content_bytes) else {
        return;
    };
    let fonts = load_fonts_from_resources(doc, resources);
    let mut ctm = base_ctm;
    let mut ctm_stack: Vec<[f32; 6]> = Vec::new();
    let mut tm = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut tlm = tm;
    let mut leading: f32 = 0.0;
    let mut font_size: f32 = 12.0;
    let mut current_font = String::new();

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => ctm_stack.push(ctm),
            "Q" => {
                if let Some(prev) = ctm_stack.pop() {
                    ctm = prev;
                }
            }
            "cm" if op.operands.len() >= 6 => {
                if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                    obj_f32(&op.operands[0]),
                    obj_f32(&op.operands[1]),
                    obj_f32(&op.operands[2]),
                    obj_f32(&op.operands[3]),
                    obj_f32(&op.operands[4]),
                    obj_f32(&op.operands[5]),
                ) {
                    ctm = mat_mul(ctm, [a, b, c, d, e, f]);
                }
            }
            "BT" => {
                tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                tlm = tm;
            }
            "ET" => {}
            "Tf" if op.operands.len() >= 2 => {
                if let Ok(name) = op.operands[0].as_name() {
                    current_font = String::from_utf8_lossy(name).to_string();
                }
                if let Some(sz) = obj_f32(&op.operands[1]) {
                    if sz > 0.0 {
                        font_size = sz;
                    }
                }
            }
            "TL" if !op.operands.is_empty() => {
                if let Some(l) = obj_f32(&op.operands[0]) {
                    leading = l;
                }
            }
            "Tm" if op.operands.len() >= 6 => {
                if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                    obj_f32(&op.operands[0]),
                    obj_f32(&op.operands[1]),
                    obj_f32(&op.operands[2]),
                    obj_f32(&op.operands[3]),
                    obj_f32(&op.operands[4]),
                    obj_f32(&op.operands[5]),
                ) {
                    tm = [a, b, c, d, e, f];
                    tlm = tm;
                }
            }
            "Td" | "TD" if op.operands.len() >= 2 => {
                if let (Some(tx), Some(ty)) = (obj_f32(&op.operands[0]), obj_f32(&op.operands[1])) {
                    if op.operator == "TD" {
                        leading = -ty;
                    }
                    tlm = mat_mul(tlm, [1.0, 0.0, 0.0, 1.0, tx, ty]);
                    tm = tlm;
                }
            }
            "T*" => {
                tlm = mat_mul(tlm, [1.0, 0.0, 0.0, 1.0, 0.0, -leading]);
                tm = tlm;
            }
            "Tj" | "'" | "\"" => {
                if op.operator == "'" || op.operator == "\"" {
                    tlm = mat_mul(tlm, [1.0, 0.0, 0.0, 1.0, 0.0, -leading]);
                    tm = tlm;
                }
                let str_operand = if op.operator == "\"" {
                    op.operands.get(2)
                } else {
                    op.operands.first()
                };
                if let Some(Object::String(bytes, _)) = str_operand {
                    let decoded = fonts
                        .get(&current_font)
                        .map(|f| f.decode(bytes))
                        .unwrap_or_else(|| decode_winansi_bytes(bytes));
                    push_text_span(&mut tm, ctm, font_size, decoded, out);
                }
            }
            "TJ" => {
                if let Some(Object::Array(arr)) = op.operands.first() {
                    let mut combined = String::new();
                    for item in arr {
                        match item {
                            Object::String(bytes, _) => {
                                let part = fonts
                                    .get(&current_font)
                                    .map(|f| f.decode(bytes))
                                    .unwrap_or_else(|| decode_winansi_bytes(bytes));
                                combined.push_str(&part);
                            }
                            Object::Real(adj) if *adj < -450.0 => {
                                if !combined.ends_with(' ') && !combined.is_empty() {
                                    combined.push(' ');
                                }
                            }
                            Object::Integer(adj) if *adj < -450 => {
                                if !combined.ends_with(' ') && !combined.is_empty() {
                                    combined.push(' ');
                                }
                            }
                            _ => {}
                        }
                    }
                    push_text_span(&mut tm, ctm, font_size, combined, out);
                }
            }
            "Do" if !op.operands.is_empty() => {
                if let Ok(xname) = op.operands[0].as_name() {
                    if let Ok(xobjs) = resources.get(b"XObject") {
                        if let Some(xdict) = resolve_dict(doc, xobjs) {
                            if let Ok(xobj_ref) = xdict.get(xname) {
                                let stream_opt = match xobj_ref {
                                    Object::Stream(s) => Some(s),
                                    Object::Reference(id) => {
                                        doc.get_object(*id).ok().and_then(|o| o.as_stream().ok())
                                    }
                                    _ => None,
                                };
                                if let Some(stream) = stream_opt {
                                    let is_form = stream
                                        .dict
                                        .get(b"Subtype")
                                        .and_then(|o| o.as_name())
                                        .map(|n| n == b"Form")
                                        .unwrap_or(false);
                                    if is_form {
                                        let form_mat = stream
                                            .dict
                                            .get(b"Matrix")
                                            .ok()
                                            .and_then(|o| o.as_array().ok())
                                            .and_then(|a| {
                                                if a.len() >= 6 {
                                                    Some([
                                                        obj_f32(&a[0])?,
                                                        obj_f32(&a[1])?,
                                                        obj_f32(&a[2])?,
                                                        obj_f32(&a[3])?,
                                                        obj_f32(&a[4])?,
                                                        obj_f32(&a[5])?,
                                                    ])
                                                } else {
                                                    None
                                                }
                                            })
                                            .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                                        let form_res = stream
                                            .dict
                                            .get(b"Resources")
                                            .ok()
                                            .and_then(|o| resolve_dict(doc, o))
                                            .unwrap_or(resources);
                                        let bytes = stream
                                            .decompressed_content()
                                            .unwrap_or_else(|_| stream.content.clone());
                                        extract_spans_from_stream(
                                            doc,
                                            &bytes,
                                            form_res,
                                            mat_mul(ctm, form_mat),
                                            depth + 1,
                                            out,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn estimate_text_width(text: &str, font_size: f32) -> f32 {
    let ems: f32 = text
        .chars()
        .map(|c| match c {
            ' ' => 0.30,
            'I' | 'i' | 'l' | '1' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' => 0.34,
            'M' | 'W' | 'm' | 'w' => 0.90,
            c if c.is_uppercase() => 0.72,
            _ => 0.56,
        })
        .sum();
    ems * font_size
}

fn push_text_span(
    tm: &mut [f32; 6],
    ctm: [f32; 6],
    font_size: f32,
    text: String,
    out: &mut Vec<TextSpan>,
) {
    if text.is_empty() || text.chars().all(|c| c.is_control()) {
        return;
    }
    let world = mat_mul(ctm, *tm);
    let eff_scale = ((world[0] * world[0] + world[1] * world[1]).sqrt()).max(0.1);
    let eff_font = (font_size * eff_scale).clamp(4.0, 96.0);
    let x_min = world[4];
    let y = world[5];
    let approx_w = estimate_text_width(&text, eff_font);
    let x_max = x_min + approx_w;

    // Advance tm.e by approximate local width so consecutive Tj in same BT stay ordered
    let local_adv = estimate_text_width(&text, font_size);
    tm[4] += local_adv;

    if text.trim().is_empty() {
        return;
    }

    out.push(TextSpan {
        x_min,
        x_max,
        y,
        font_size: eff_font,
        text,
    });
}

fn group_spans_into_lines(mut spans: Vec<TextSpan>) -> Vec<TextLine> {
    if spans.is_empty() {
        return Vec::new();
    }
    // Sort top-to-bottom (y descending), then left-to-right
    spans.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x_min.partial_cmp(&b.x_min).unwrap_or(std::cmp::Ordering::Equal))
    });

    // Cluster into horizontal bands with |dy| <= 6.0pt
    let mut y_bands: Vec<Vec<TextSpan>> = Vec::new();
    for sp in spans {
        if let Some(band) = y_bands.last_mut() {
            let band_y = band[0].y;
            if (band_y - sp.y).abs() <= 6.0 {
                band.push(sp);
                continue;
            }
        }
        y_bands.push(vec![sp]);
    }

    let mut lines = Vec::new();
    for mut band in y_bands {
        band.sort_by(|a, b| {
            a.x_min
                .partial_cmp(&b.x_min)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut current: Option<(f32, f32, f32, f32, String)> = None;
        for sp in band {
            if let Some((x_min, x_max, y, fs, ref mut text)) = current {
                let gap = sp.x_min - x_max;
                let column_break = (fs * 3.0).clamp(40.0, 80.0);
                if gap > column_break {
                    lines.push(TextLine {
                        x_min,
                        x_max,
                        y,
                        text: collapse_spaces(text),
                    });
                    current = Some((sp.x_min, sp.x_max, sp.y, sp.font_size, sp.text));
                } else {
                    if gap > (fs * 0.38).max(4.0) && !text.ends_with(' ') && !sp.text.starts_with(' ')
                    {
                        text.push(' ');
                    }
                    text.push_str(&sp.text);
                    current = Some((x_min, x_max.max(sp.x_max), (y + sp.y) * 0.5, fs.max(sp.font_size), std::mem::take(text)));
                }
            } else {
                current = Some((sp.x_min, sp.x_max, sp.y, sp.font_size, sp.text));
            }
        }
        if let Some((x_min, x_max, y, _, text)) = current {
            let clean = collapse_spaces(&text);
            if !clean.is_empty() {
                lines.push(TextLine {
                    x_min,
                    x_max,
                    y,
                    text: clean,
                });
            }
        }
    }

    lines.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x_min.partial_cmp(&b.x_min).unwrap_or(std::cmp::Ordering::Equal))
    });
    lines
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold_upper(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ã' | 'â' | 'ä' | 'Á' | 'À' | 'Ã' | 'Â' | 'Ä' => 'A',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' | 'Ó' | 'Ò' | 'Õ' | 'Ô' | 'Ö' => 'O',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ç' | 'Ç' => 'C',
            other => other.to_ascii_uppercase(),
        })
        .collect()
}

fn is_valid_youtube_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_lower = host.to_ascii_lowercase();
    host_lower == "youtu.be"
        || host_lower == "youtube.com"
        || host_lower.ends_with(".youtube.com")
}

fn extract_page_links(doc: &Document, page_id: ObjectId) -> Vec<LinkAnnot> {
    let mut out = Vec::new();
    let Ok(page_dict) = doc.get_dictionary(page_id) else {
        return out;
    };
    let Ok(annots_obj) = page_dict.get(b"Annots") else {
        return out;
    };
    let annots_arr = match annots_obj {
        Object::Array(a) => a,
        Object::Reference(id) => match doc.get_object(*id) {
            Ok(Object::Array(a)) => a,
            _ => return out,
        },
        _ => return out,
    };

    for item in annots_arr {
        let Some(dict) = resolve_dict(doc, item) else {
            continue;
        };
        let is_link = dict
            .get(b"Subtype")
            .and_then(|o| o.as_name())
            .map(|n| n == b"Link")
            .unwrap_or(false);
        if !is_link {
            continue;
        }
        let rect = dict
            .get(b"Rect")
            .ok()
            .and_then(|o| o.as_array().ok())
            .and_then(|a| {
                if a.len() >= 4 {
                    Some([
                        obj_f32(&a[0])?,
                        obj_f32(&a[1])?,
                        obj_f32(&a[2])?,
                        obj_f32(&a[3])?,
                    ])
                } else {
                    None
                }
            });
        let Some([r0, r1, r2, r3]) = rect else {
            continue;
        };
        let uri = dict
            .get(b"A")
            .ok()
            .and_then(|o| resolve_dict(doc, o))
            .and_then(|action| action.get(b"URI").ok())
            .and_then(|u| match u {
                Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).trim().to_string()),
                _ => None,
            });
        if let Some(url) = uri {
            if is_valid_youtube_url(&url) {
                out.push(LinkAnnot {
                    x_min: r0.min(r2),
                    y_min: r1.min(r3),
                    x_max: r0.max(r2),
                    y_max: r1.max(r3),
                    url,
                });
            }
        }
    }
    out
}

fn page_width(doc: &Document, page_id: ObjectId) -> f32 {
    if let Ok(dict) = doc.get_dictionary(page_id) {
        if let Ok(Object::Array(mb)) = dict.get(b"MediaBox") {
            if mb.len() >= 4 {
                if let (Some(x0), Some(x1)) = (obj_f32(&mb[0]), obj_f32(&mb[2])) {
                    return (x1 - x0).abs().max(100.0);
                }
            }
        }
    }
    810.0
}

fn extract_week_number(lines: &[TextLine]) -> Option<u32> {
    for l in lines {
        let up = fold_upper(&l.text);
        if let Some(idx) = up.find("SEMANA") {
            let after = up[idx + "SEMANA".len()..].trim_start_matches(|c: char| !c.is_ascii_digit());
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u32>() {
                if n > 0 {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn extract_treino_code(lines: &[TextLine]) -> Option<(String, f32)> {
    for l in lines {
        let up = fold_upper(&l.text);
        if let Some(idx) = up.find("TREINO") {
            let rest = up[idx + "TREINO".len()..].trim_start();
            let first_word = rest.split_whitespace().next().unwrap_or("");
            let letters: String = first_word
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            if letters.len() == 1 {
                return Some((letters, l.y));
            }
        }
    }
    None
}

fn extract_stage_label(lines: &[TextLine]) -> String {
    let mut etapa = String::new();
    let mut stage_name = String::new();
    for l in lines {
        let up = fold_upper(&l.text);
        if up.contains("ETAPA") && etapa.is_empty() {
            etapa = l.text.replace("ETAPA", " ETAPA");
            etapa = collapse_spaces(&etapa);
        } else if stage_name.is_empty() {
            if up.contains("CONSOLIDACAO") {
                stage_name = "CONSOLIDAÇÃO".to_string();
            } else if up.contains("ALVO") {
                stage_name = "ALVO".to_string();
            } else if up.starts_with("BASE") || up.contains("BASE ACADEMIA") {
                stage_name = "BASE".to_string();
            }
        }
    }
    match (etapa.is_empty(), stage_name.is_empty()) {
        (false, false) => format!("{etapa} · {stage_name}"),
        (false, true) => etapa,
        _ => String::new(),
    }
}

fn beautify_workout_title(raw: &str) -> String {
    let up = fold_upper(raw).replace(' ', "");
    match up.as_str() {
        "PEITO,OMBROEBICEPS" => "PEITO, OMBRO E BÍCEPS".to_string(),
        "MEMBROSINFERIORES+ABS" => "MEMBROS INFERIORES + ABS".to_string(),
        "COSTASETRICEPS" => "COSTAS E TRÍCEPS".to_string(),
        _ => collapse_spaces(&raw.replace(',', ", ").replace('+', " + ")),
    }
}

fn classify_method(label_raw: &str) -> (WorkoutMethod, String) {
    let clean = collapse_spaces(label_raw);
    let up = fold_upper(&clean);
    let method = if up.contains("AQUECIMENTO") || up.contains("MOBILIDADE") {
        WorkoutMethod::Warmup
    } else if up.contains("BI-SET") || up.contains("BI SET") || up.contains("BISET") {
        WorkoutMethod::BiSet
    } else if up.contains("DROP") {
        WorkoutMethod::DropSet
    } else if up.contains("PESADAS") && up.contains("LEVES") {
        WorkoutMethod::HeavyLight
    } else if up.contains("PIRAMIDE") {
        WorkoutMethod::Pyramid
    } else if up.contains("ABDOM") {
        WorkoutMethod::Abdominal
    } else {
        WorkoutMethod::RepTarget
    };
    (method, method.label_pt().to_string())
}

#[derive(Debug, Clone)]
struct BlockHeader {
    block_number: u32,
    method: WorkoutMethod,
    method_label: String,
    x_min: f32,
    x_max: f32,
    y: f32,
    line_index: usize,
}

fn parse_bloco_header(line: &TextLine, line_index: usize) -> Option<BlockHeader> {
    let up = fold_upper(&line.text);
    let trimmed_up = up.trim_start();
    if !trimmed_up.starts_with("BLOCO") {
        return None;
    }
    let after_bloco = trimmed_up["BLOCO".len()..].trim_start();
    let digits: String = after_bloco.chars().take_while(|c| c.is_ascii_digit()).collect();
    let block_number = digits.parse::<u32>().ok()?;

    // Extract original-case method text after the block number and separator (-, –, :)
    let orig_after = line
        .text
        .split_once(&digits)
        .map(|(_, r)| r)
        .unwrap_or("")
        .trim_start_matches(|c: char| c == ' ' || c == '-' || c == '–' || c == '—' || c == ':')
        .trim();

    let (method, method_label) = classify_method(orig_after);
    Some(BlockHeader {
        block_number,
        method,
        method_label,
        x_min: line.x_min,
        x_max: line.x_max,
        y: line.y,
        line_index,
    })
}

fn is_boilerplate_line(text: &str) -> bool {
    let up = fold_upper(text);
    let t = up.trim();
    if t.is_empty() {
        return true;
    }
    if t.starts_with("INTERVALO")
        || t.starts_with("DESCANSO")
        || t.contains("CLIQUE NO")
        || t.contains("CLIQUE AQUI")
        || t.contains("ASSISTIR")
        || t.contains("TIME HIBRIDO")
        || t.contains("MUSCULACAO")
        || t.contains("SEMANA ")
        || t.starts_with("TREINO ")
        || t.contains("ETAPA")
        || t.contains("CPF")
        || t.contains('@')
        || t == "VIDEO"
        || t == "PLAY"
    {
        return true;
    }
    // Purely numeric page number or time pill like "1:30" / "60S"
    if t.chars().all(|c| c.is_ascii_digit() || c == ':' || c == 'S' || c == ' ') && t.len() <= 6 {
        return true;
    }
    false
}

fn starts_with_sets_prefix(text: &str) -> bool {
    let trimmed = text.trim_start();
    let digits_len = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_len == 0 || digits_len > 2 {
        return false;
    }
    let rest = trimmed[digits_len..].trim_start();
    rest.starts_with('x') || rest.starts_with('X')
}

fn strip_trailing_time(name: &str) -> (String, Option<String>) {
    let trimmed = name.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() >= 2 {
        let last_up = fold_upper(parts[parts.len() - 1]);
        if let Some(num) = last_up.strip_suffix("MIN") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                let clean = parts[..parts.len() - 1].join(" ");
                return (clean, Some(format!("{num} min")));
            }
        }
        if let Some(num) = last_up.strip_suffix("SEG").or_else(|| last_up.strip_suffix('S')) {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                let clean = parts[..parts.len() - 1].join(" ");
                return (clean, Some(format!("{num} s")));
            }
        }
    }
    (trimmed.to_string(), None)
}

pub fn parse_prescription_line(method: WorkoutMethod, raw: &str) -> Vec<ParsedWorkoutExercise> {
    let clean_raw = collapse_spaces(raw);
    if clean_raw.is_empty() {
        return Vec::new();
    }

    // Parse leading "<N> X ..." if present
    let mut target_sets: Option<u32> = None;
    let mut target_reps_text = String::new();
    let mut body = clean_raw.as_str();

    if starts_with_sets_prefix(body) {
        let digits: String = body.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(sets) = digits.parse::<u32>() {
            target_sets = Some(sets);
            let after_digits = body[digits.len()..].trim_start();
            // Skip 'x' / 'X'
            let after_x = after_digits[1..].trim_start();
            let up_after_x = fold_upper(after_x);

            // Pattern 1: "6 PESADAS 12 LEVES <NAME>"
            if let Some(rest_after_heavy) = parse_heavy_light_prefix(after_x, &up_after_x) {
                target_reps_text = rest_after_heavy.0;
                body = rest_after_heavy.1;
            }
            // Pattern 2: "<R> <D> DROPS <NAME>"
            else if let Some((reps_str, rest_name)) = parse_drops_prefix(after_x, &up_after_x) {
                target_reps_text = reps_str;
                body = rest_name;
            }
            // Pattern 3: "<R> <NAME>" (leading rep count or range like "15" or "12-15" or "10/12")
            else if let Some((reps_str, rest_name)) = parse_simple_reps_prefix(after_x) {
                target_reps_text = reps_str;
                body = rest_name;
            } else {
                // Pattern 4: "4 X PULLDOWN" or "2X SEQUÊNCIA TABATA"
                body = after_x;
            }
        }
    } else if method == WorkoutMethod::Warmup {
        target_sets = Some(1);
        target_reps_text = "Mobilidade".to_string();
    } else if method == WorkoutMethod::Abdominal {
        target_sets = Some(1);
    }

    // If abdominal/warmup with TABATA and empty reps_text, label cleanly as "Tabata"
    if target_reps_text.is_empty() && fold_upper(body).contains("TABATA") {
        target_reps_text = "Tabata".to_string();
    }

    // Split on '+' for BI-SET (or multi-exercise lines)
    let raw_parts: Vec<&str> = if method == WorkoutMethod::BiSet || body.contains('+') {
        body.split('+')
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .collect()
    } else {
        vec![body.trim()]
    };

    let mut out = Vec::new();
    for (idx, part) in raw_parts.into_iter().enumerate() {
        let (clean_name, time_override) = strip_trailing_time(part);
        if clean_name.is_empty() {
            continue;
        }
        let reps_text = time_override.unwrap_or_else(|| target_reps_text.clone());
        let is_weighted = infer_is_weighted(method, &clean_name, &reps_text);
        let canonical_key = canonicalize_exercise_key(&clean_name);

        out.push(ParsedWorkoutExercise {
            order_index: idx as u32,
            display_name: clean_name,
            canonical_key,
            target_sets,
            target_reps_text: reps_text,
            prescription_raw: clean_raw.clone(),
            is_weighted,
            video_url: None,
        });
    }
    out
}

fn parse_heavy_light_prefix<'a>(orig: &'a str, up: &str) -> Option<(String, &'a str)> {
    // Matches "<N1> PESADAS <N2> LEVES <REST>"
    let tokens_up: Vec<&str> = up.split_whitespace().collect();
    if tokens_up.len() >= 5
        && tokens_up[0].chars().all(|c| c.is_ascii_digit())
        && tokens_up[1].starts_with("PESADA")
        && tokens_up[2].chars().all(|c| c.is_ascii_digit())
        && tokens_up[3].starts_with("LEVE")
    {
        let label = format!("{} pesadas + {} leves", tokens_up[0], tokens_up[2]);
        let rest = skip_n_words(orig, 4);
        return Some((label, rest));
    }
    None
}

fn parse_drops_prefix<'a>(orig: &'a str, up: &str) -> Option<(String, &'a str)> {
    // Matches "<REPS> <DROPS_N> DROPS <REST>"
    let tokens_up: Vec<&str> = up.split_whitespace().collect();
    if tokens_up.len() >= 4
        && tokens_up[0].chars().all(|c| c.is_ascii_digit())
        && tokens_up[1].chars().all(|c| c.is_ascii_digit())
        && tokens_up[2].starts_with("DROP")
    {
        let label = format!("{} ({} drops)", tokens_up[0], tokens_up[1]);
        let rest = skip_n_words(orig, 3);
        return Some((label, rest));
    }
    None
}

fn parse_simple_reps_prefix(orig: &str) -> Option<(String, &str)> {
    let first = orig.split_whitespace().next()?;
    let is_rep_token = !first.is_empty()
        && first.chars().next().is_some_and(|c| c.is_ascii_digit())
        && first
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c == '/' || c == 'a' || c == 'A');
    if !is_rep_token {
        return None;
    }
    let rest = skip_n_words(orig, 1);
    if rest.is_empty() {
        return None;
    }
    Some((first.to_string(), rest))
}

fn skip_n_words(s: &str, n: usize) -> &str {
    let mut idx = 0usize;
    let bytes = s.as_bytes();
    for _ in 0..n {
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
    }
    s[idx..].trim_start()
}

pub fn parse_time_hibrido_pdf(
    pdf_bytes: &[u8],
    source_filename: &str,
) -> Result<ParsedWorkoutProgram> {
    let doc = Document::load_mem(pdf_bytes)
        .map_err(|e| anyhow!("Não foi possível ler o arquivo PDF: {e}"))?;

    let pages: BTreeMap<u32, ObjectId> = doc.get_pages();
    if pages.is_empty() {
        bail!("O PDF não contém páginas legíveis.");
    }

    let mut templates: Vec<ParsedWorkoutTemplate> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut total_youtube_links: u32 = 0;

    for (&page_num, &page_id) in &pages {
        let Ok(content_bytes) = doc.get_page_content(page_id) else {
            continue;
        };
        let page_dict = match doc.get_dictionary(page_id) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let empty_dict = Dictionary::new();
        let resources = page_dict
            .get(b"Resources")
            .ok()
            .and_then(|o| resolve_dict(&doc, o))
            .unwrap_or(&empty_dict);

        let mut spans = Vec::new();
        extract_spans_from_stream(
            &doc,
            &content_bytes,
            resources,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            0,
            &mut spans,
        );
        if spans.is_empty() {
            continue;
        }
        let lines = group_spans_into_lines(spans.clone());
        let joined_upper: String = lines
            .iter()
            .map(|l| fold_upper(&l.text))
            .collect::<Vec<_>>()
            .join(" ");

        // Quick-filter: Musculação workout pages only (skip running 3KM, cover, promo)
        if !joined_upper.contains("MUSCULACAO") {
            continue;
        }
        let Some(week_number) = extract_week_number(&lines) else {
            continue;
        };
        let Some((code, treino_y)) = extract_treino_code(&lines) else {
            continue;
        };

        let stage_label = extract_stage_label(&lines);
        let p_width = page_width(&doc, page_id);
        let links = extract_page_links(&doc, page_id);

        // Identify all BLOCO headers
        let mut headers: Vec<BlockHeader> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| parse_bloco_header(l, i))
            .collect();

        if headers.is_empty() {
            warnings.push(format!(
                "Página {page_num} (Semana {week_number} Treino {code}) sem blocos identificados."
            ));
            continue;
        }

        // Extract workout muscle-group title (lines below TREINO <CODE> and above first BLOCO)
        let first_block_y = headers
            .iter()
            .map(|h| h.y)
            .fold(f32::NEG_INFINITY, f32::max);
        let title_lines: Vec<String> = lines
            .iter()
            .filter(|l| l.y < treino_y - 2.0 && l.y > first_block_y + 8.0 && !is_boilerplate_line(&l.text))
            .map(|l| l.text.clone())
            .collect();
        let title = if title_lines.is_empty() {
            format!("Treino {code}")
        } else {
            beautify_workout_title(&collapse_spaces(&title_lines.join(" ")))
        };

        // Group headers into vertical rows (|y1 - y2| <= 28pt) to detect side-by-side blocks
        headers.sort_by(|a, b| {
            b.y.partial_cmp(&a.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x_min.partial_cmp(&b.x_min).unwrap_or(std::cmp::Ordering::Equal))
        });

        let mut header_rows: Vec<Vec<BlockHeader>> = Vec::new();
        for h in headers {
            if let Some(row) = header_rows.last_mut() {
                if (row[0].y - h.y).abs() <= 28.0 {
                    row.push(h);
                    continue;
                }
            }
            header_rows.push(vec![h]);
        }
        for row in &mut header_rows {
            row.sort_by(|a, b| {
                a.x_min
                    .partial_cmp(&b.x_min)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }

        let header_line_indices: std::collections::HashSet<usize> = header_rows
            .iter()
            .flatten()
            .map(|h| h.line_index)
            .collect();

        // Build spatial zone for every block
        let mut parsed_blocks: Vec<ParsedWorkoutBlock> = Vec::new();
        for (row_idx, row) in header_rows.iter().enumerate() {
            let row_top_y = row.iter().map(|h| h.y).fold(f32::NEG_INFINITY, f32::max);
            let row_bottom_y = if let Some(next_row) = header_rows.get(row_idx + 1) {
                next_row
                    .iter()
                    .map(|h| h.y)
                    .fold(f32::NEG_INFINITY, f32::max)
                    + 8.0
            } else {
                0.0
            };

            let mut x_bounds: Vec<(f32, f32)> = Vec::with_capacity(row.len());
            for i in 0..row.len() {
                let x_lo = if i == 0 {
                    0.0
                } else {
                    let prev_cx = (row[i - 1].x_min + row[i - 1].x_max) * 0.5;
                    let cur_cx = (row[i].x_min + row[i].x_max) * 0.5;
                    (prev_cx + cur_cx) * 0.5
                };
                let x_hi = if i + 1 == row.len() {
                    p_width
                } else {
                    let cur_cx = (row[i].x_min + row[i].x_max) * 0.5;
                    let next_cx = (row[i + 1].x_min + row[i + 1].x_max) * 0.5;
                    (cur_cx + next_cx) * 0.5
                };
                x_bounds.push((x_lo, x_hi));
            }

            for (col_idx, hdr) in row.iter().enumerate() {
                let (zx_min, zx_max) = x_bounds[col_idx];
                let owned_zone_lines: Vec<TextLine>;
                let zone_lines_refs: Vec<&TextLine> = if row.len() > 1 {
                    // Partition raw spans by x_min BEFORE line grouping so wide left-column
                    // prescriptions never merge into the right column's block.
                    let x_lo_check = if col_idx == 0 { f32::NEG_INFINITY } else { zx_min };
                    let col_spans: Vec<TextSpan> = spans
                        .iter()
                        .filter(|sp| {
                            sp.y < row_top_y - 4.0
                                && sp.y >= row_bottom_y
                                && sp.x_min >= x_lo_check
                                && sp.x_min < zx_max
                        })
                        .cloned()
                        .collect();
                    owned_zone_lines = group_spans_into_lines(col_spans)
                        .into_iter()
                        .filter(|l| !is_boilerplate_line(&l.text))
                        .collect();
                    owned_zone_lines.iter().collect()
                } else {
                    lines
                        .iter()
                        .enumerate()
                        .filter(|(idx, l)| {
                            !header_line_indices.contains(idx)
                                && l.y < row_top_y - 4.0
                                && l.y >= row_bottom_y
                                && l.cx() >= zx_min
                                && l.cx() <= zx_max
                                && !is_boilerplate_line(&l.text)
                        })
                        .map(|(_, l)| l)
                        .collect()
                };

                let zone_links: Vec<&LinkAnnot> = links
                    .iter()
                    .filter(|lk| {
                        lk.cy() <= row_top_y + 12.0
                            && lk.cy() >= row_bottom_y - 12.0
                            && lk.cx() >= zx_min - 15.0
                            && lk.cx() <= zx_max + 15.0
                    })
                    .collect();

                let exercises =
                    extract_exercises_in_block(hdr.method, &zone_lines_refs, &zone_links);
                for ex in &exercises {
                    if ex.video_url.is_some() {
                        total_youtube_links += 1;
                    }
                }

                parsed_blocks.push(ParsedWorkoutBlock {
                    block_number: hdr.block_number,
                    method: hdr.method,
                    method_label: hdr.method_label.clone(),
                    order_index: 0,
                    exercises,
                });
            }
        }

        // Order blocks by block_number ascending and assign sequential order_index
        parsed_blocks.sort_by_key(|b| b.block_number);
        for (i, b) in parsed_blocks.iter_mut().enumerate() {
            b.order_index = i as u32;
        }

        templates.push(ParsedWorkoutTemplate {
            week_number,
            stage_label,
            code,
            title,
            order_index: 0,
            blocks: parsed_blocks,
        });
    }

    if templates.is_empty() {
        bail!(
            "Nenhum treino de Musculação no formato Time Híbrido foi encontrado no PDF."
        );
    }

    templates.sort_by(|a, b| {
        a.week_number
            .cmp(&b.week_number)
            .then_with(|| a.code.cmp(&b.code))
    });
    for (idx, t) in templates.iter_mut().enumerate() {
        t.order_index = idx as u32;
    }

    let total_weeks = templates.iter().map(|t| t.week_number).max().unwrap_or(1);
    let name = format!("Time Híbrido ({total_weeks} semanas)");

    Ok(ParsedWorkoutProgram {
        name,
        source_filename: source_filename.to_string(),
        total_weeks,
        templates,
        youtube_links_count: total_youtube_links,
        warnings,
    })
}

fn extract_exercises_in_block(
    method: WorkoutMethod,
    zone_lines: &[&TextLine],
    zone_links: &[&LinkAnnot],
) -> Vec<ParsedWorkoutExercise> {
    if zone_lines.is_empty() {
        return Vec::new();
    }

    // Cluster lines into horizontal columns if side-by-side items exist inside a single block
    // (e.g., Treino B BLOCO 01: mobility on left, bodyweight squats on right)
    let mut by_x: Vec<&TextLine> = zone_lines.to_vec();
    by_x.sort_by(|a, b| {
        a.x_min
            .partial_cmp(&b.x_min)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut x_clusters: Vec<(f32, f32, Vec<&TextLine>)> = Vec::new();
    for line in by_x {
        if let Some((_cmin, cmax, clines)) = x_clusters.last_mut() {
            if line.x_min <= *cmax + 15.0 {
                *cmax = cmax.max(line.x_max);
                clines.push(line);
                continue;
            }
        }
        x_clusters.push((line.x_min, line.x_max, vec![line]));
    }

    let mut exercises: Vec<ParsedWorkoutExercise> = Vec::new();
    for (cmin, cmax, mut clines) in x_clusters {
        clines.sort_by(|a, b| {
            b.y.partial_cmp(&a.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x_min.partial_cmp(&b.x_min).unwrap_or(std::cmp::Ordering::Equal))
        });

        // Merge vertically wrapped lines into logical prescription items
        let mut items: Vec<(String, f32, f32)> = Vec::new(); // (text, y_top, y_bot)
        for line in clines {
            let starts_new = starts_with_sets_prefix(&line.text);
            if let Some((prev_text, _y_top, y_bot)) = items.last_mut() {
                let dy = (*y_bot - line.y).abs();
                if !starts_new && dy <= 42.0 {
                    prev_text.push(' ');
                    prev_text.push_str(&line.text);
                    *y_bot = line.y;
                    continue;
                }
            }
            items.push((line.text.clone(), line.y, line.y));
        }

        // Collect links aligned horizontally with this cluster
        let cluster_cx = (cmin + cmax) * 0.5;
        let cluster_links: Vec<&LinkAnnot> = zone_links
            .iter()
            .copied()
            .filter(|lk| {
                let overlaps_x = lk.x_max >= cmin - 25.0 && lk.x_min <= cmax + 25.0;
                overlaps_x || zone_links.len() == 1
            })
            .collect();

        for (item_text, y_top, y_bot) in items {
            let item_cy = (y_top + y_bot) * 0.5;
            let mut parsed = parse_prescription_line(method, &item_text);

            // Find best YouTube link(s) for this item
            let mut ranked_links: Vec<(&LinkAnnot, f32)> = cluster_links
                .iter()
                .map(|lk| {
                    let dx = (lk.cx() - cluster_cx) * 0.3;
                    let dy = lk.cy() - item_cy;
                    (*lk, dx * dx + dy * dy)
                })
                .collect();
            ranked_links.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

            if parsed.len() == 2 && ranked_links.len() >= 2 && ranked_links[0].0.url != ranked_links[1].0.url {
                // Sort the top 2 links left-to-right / top-to-bottom to match exercise order
                let mut pair = [ranked_links[0].0, ranked_links[1].0];
                pair.sort_by(|a, b| {
                    a.cx()
                        .partial_cmp(&b.cx())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                parsed[0].video_url = Some(pair[0].url.clone());
                parsed[1].video_url = Some(pair[1].url.clone());
            } else if let Some((best, _)) = ranked_links.first() {
                for ex in &mut parsed {
                    ex.video_url = Some(best.url.clone());
                }
            }

            exercises.extend(parsed);
        }
    }

    for (idx, ex) in exercises.iter_mut().enumerate() {
        ex.order_index = idx as u32;
    }
    exercises
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::{Dictionary, Document, Object, Stream};

    fn winansi_bytes(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| {
                let cp = c as u32;
                if cp <= 0xFF { cp as u8 } else { b'?' }
            })
            .collect()
    }

    fn text_op(x: f32, y: f32, text: &str) -> Vec<Operation> {
        vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), Object::Integer(14)]),
            Operation::new(
                "Tm",
                vec![
                    Object::Real(1.0),
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(1.0),
                    Object::Real(x),
                    Object::Real(y),
                ],
            ),
            Operation::new("Tj", vec![Object::string_literal(winansi_bytes(text))]),
            Operation::new("ET", vec![]),
        ]
    }

    fn build_synthetic_pdf() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Font".to_vec())),
            ("Subtype", Object::Name(b"Type1".to_vec())),
            ("BaseFont", Object::Name(b"Helvetica".to_vec())),
            ("Encoding", Object::Name(b"WinAnsiEncoding".to_vec())),
        ]));
        let resources_id = doc.add_object(Dictionary::from_iter(vec![(
            "Font",
            Object::Dictionary(Dictionary::from_iter(vec![("F1", Object::Reference(font_id))])),
        )]));

        let add_page = |doc: &mut Document, ops: Vec<Operation>, links: Vec<([f32; 4], &str)>| {
            let content = Content { operations: ops };
            let content_id = doc.add_object(Stream::new(Dictionary::new(), content.encode().unwrap()));
            let mut annot_refs = Vec::new();
            for (rect, uri) in links {
                let action = Dictionary::from_iter(vec![
                    ("S", Object::Name(b"URI".to_vec())),
                    ("URI", Object::string_literal(uri)),
                ]);
                let annot_id = doc.add_object(Dictionary::from_iter(vec![
                    ("Type", Object::Name(b"Annot".to_vec())),
                    ("Subtype", Object::Name(b"Link".to_vec())),
                    (
                        "Rect",
                        Object::Array(rect.iter().map(|v| Object::Real(*v)).collect()),
                    ),
                    ("A", Object::Dictionary(action)),
                ]));
                annot_refs.push(Object::Reference(annot_id));
            }
            let mut page_dict = Dictionary::from_iter(vec![
                ("Type", Object::Name(b"Page".to_vec())),
                ("Parent", Object::Reference(pages_id)),
                ("Resources", Object::Reference(resources_id)),
                (
                    "MediaBox",
                    Object::Array(vec![
                        Object::Integer(0),
                        Object::Integer(0),
                        Object::Integer(810),
                        Object::Integer(1440),
                    ]),
                ),
                ("Contents", Object::Reference(content_id)),
            ]);
            if !annot_refs.is_empty() {
                page_dict.set("Annots", Object::Array(annot_refs));
            }
            doc.add_object(page_dict)
        };

        // Page 1: Running 3KM page (must be ignored)
        let mut p1 = Vec::new();
        p1.extend(text_op(60.0, 1300.0, "CORRIDA 3KM"));
        p1.extend(text_op(60.0, 1250.0, "SEMANA 1"));
        p1.extend(text_op(60.0, 1200.0, "TREINO A"));
        let p1_id = add_page(&mut doc, p1, vec![]);

        // Page 2: Treino A with side-by-side BLOCO 03 & BLOCO 04
        let mut p2 = Vec::new();
        p2.extend(text_op(60.0, 1380.0, "1ª ETAPA BASE"));
        p2.extend(text_op(60.0, 1340.0, "MUSCULAÇÃO"));
        p2.extend(text_op(60.0, 1300.0, "SEMANA 1"));
        p2.extend(text_op(60.0, 1260.0, "TREINO A"));
        p2.extend(text_op(60.0, 1220.0, "PEITO, OMBRO E BÍCEPS"));
        p2.extend(text_op(50.0, 1140.0, "BLOCO 01 - AQUECIMENTO"));
        p2.extend(text_op(50.0, 1090.0, "AQUECIMENTO/MOBILIDADE SUPERIORES"));
        p2.extend(text_op(50.0, 1000.0, "BLOCO 02 - BI-SET"));
        p2.extend(text_op(50.0, 950.0, "4 X 15 PECKDECK + FLEXÃO C/ PONTO ZERO"));
        p2.extend(text_op(50.0, 860.0, "BLOCO 03 - META DE REPETIÇÕES"));
        p2.extend(text_op(450.0, 860.0, "BLOCO 04 - META DE REPETIÇÕES"));
        p2.extend(text_op(50.0, 810.0, "4 X 15 SUPINO INCLINADO C/ HALTERES"));
        p2.extend(text_op(450.0, 810.0, "4 X 12 ELEVACÃO FRONTAL C/ HALTERES"));
        let p2_id = add_page(
            &mut doc,
            p2,
            vec![
                ([40.0, 1070.0, 380.0, 1120.0], "https://youtu.be/warmupA"),
                ([40.0, 930.0, 380.0, 980.0], "https://youtu.be/bisetA"),
                ([40.0, 790.0, 380.0, 840.0], "https://youtu.be/supinoA"),
                ([440.0, 790.0, 780.0, 840.0], "https://youtu.be/elevacaoA"),
            ],
        );

        // Page 3: Treino B with 2 side-by-side warmup items (left wraps onto 2 lines)
        let mut p3 = Vec::new();
        p3.extend(text_op(60.0, 1380.0, "1ª ETAPA BASE"));
        p3.extend(text_op(60.0, 1340.0, "MUSCULAÇÃO"));
        p3.extend(text_op(60.0, 1300.0, "SEMANA 1"));
        p3.extend(text_op(60.0, 1260.0, "TREINO B"));
        p3.extend(text_op(60.0, 1220.0, "MEMBROS INFERIORES + ABS"));
        p3.extend(text_op(50.0, 1140.0, "BLOCO 01 - AQUECIMENTO"));
        p3.extend(text_op(50.0, 1090.0, "FLEXIBILIDADE E"));
        p3.extend(text_op(50.0, 1068.0, "MOBILIDADE INFERIORES"));
        p3.extend(text_op(440.0, 1080.0, "4 X 15 AGACHAMENTO C/ PESO DO CORPO"));
        p3.extend(text_op(50.0, 980.0, "BLOCO 02 - ABDOMINAL"));
        p3.extend(text_op(50.0, 930.0, "2X SEQUÊNCIA TABATA"));
        let p3_id = add_page(
            &mut doc,
            p3,
            vec![
                ([40.0, 1055.0, 360.0, 1110.0], "https://youtu.be/mobB"),
                ([430.0, 1060.0, 780.0, 1110.0], "https://youtu.be/agachaB"),
                ([40.0, 910.0, 380.0, 960.0], "https://youtu.be/tabataB"),
            ],
        );

        // Page 4: Promo page (must be ignored)
        let mut p4 = Vec::new();
        p4.extend(text_op(100.0, 1000.0, "TIME HÍBRIDO PROMOÇÃO"));
        let p4_id = add_page(&mut doc, p4, vec![]);

        let pages = Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Pages".to_vec())),
            ("Count", Object::Integer(4)),
            (
                "Kids",
                Object::Array(vec![
                    Object::Reference(p1_id),
                    Object::Reference(p2_id),
                    Object::Reference(p3_id),
                    Object::Reference(p4_id),
                ]),
            ),
        ]);
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Catalog".to_vec())),
            ("Pages", Object::Reference(pages_id)),
        ]));
        doc.trailer.set("Root", Object::Reference(catalog_id));

        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn test_parse_prescription_all_time_hibrido_patterns() {
        let r1 = parse_prescription_line(WorkoutMethod::RepTarget, "4 X 15 SUPINO INCLINADO C/ HALTERES");
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].target_sets, Some(4));
        assert_eq!(r1[0].target_reps_text, "15");
        assert_eq!(r1[0].display_name, "SUPINO INCLINADO C/ HALTERES");
        assert!(r1[0].is_weighted);

        let r2 = parse_prescription_line(
            WorkoutMethod::RepTarget,
            "4X 10 PECK DECK INVERTIDO (CRUCIFIXO INVERTIDO)",
        );
        assert_eq!(r2.len(), 1);
        assert_eq!(r2[0].target_sets, Some(4));
        assert_eq!(r2[0].target_reps_text, "10");

        let r3 = parse_prescription_line(WorkoutMethod::RepTarget, "4 X PULLDOWN");
        assert_eq!(r3.len(), 1);
        assert_eq!(r3[0].target_sets, Some(4));
        assert_eq!(r3[0].target_reps_text, "");
        assert_eq!(r3[0].display_name, "PULLDOWN");

        let r4 = parse_prescription_line(WorkoutMethod::DropSet, "4 X 15 4 DROPS CADEIRA EXTENSORA");
        assert_eq!(r4.len(), 1);
        assert_eq!(r4[0].target_sets, Some(4));
        assert_eq!(r4[0].target_reps_text, "15 (4 drops)");
        assert_eq!(r4[0].display_name, "CADEIRA EXTENSORA");

        let r5 = parse_prescription_line(
            WorkoutMethod::HeavyLight,
            "4 X 6 PESADAS 12 LEVES AFUNDO NO SMITH",
        );
        assert_eq!(r5.len(), 1);
        assert_eq!(r5[0].target_sets, Some(4));
        assert_eq!(r5[0].target_reps_text, "6 pesadas + 12 leves");
        assert_eq!(r5[0].display_name, "AFUNDO NO SMITH");

        let r6 = parse_prescription_line(WorkoutMethod::BiSet, "4 X 15 LEG PRESS HORIZONTAL+ PASSADA");
        assert_eq!(r6.len(), 2);
        assert_eq!(r6[0].display_name, "LEG PRESS HORIZONTAL");
        assert_eq!(r6[1].display_name, "PASSADA");
        assert_eq!(r6[0].target_sets, Some(4));
        assert_eq!(r6[1].target_sets, Some(4));

        let r7 = parse_prescription_line(
            WorkoutMethod::BiSet,
            "4 X 10 AGACHAMENTO LIVRE + CADEIRA CHINESA 1MIN",
        );
        assert_eq!(r7.len(), 2);
        assert_eq!(r7[0].display_name, "AGACHAMENTO LIVRE");
        assert_eq!(r7[1].display_name, "CADEIRA CHINESA");
        assert_eq!(r7[1].target_reps_text, "1 min");
        assert!(!r7[1].is_weighted);

        let r8 = parse_prescription_line(WorkoutMethod::Abdominal, "2X SEQUÊNCIA TABATA");
        assert_eq!(r8.len(), 1);
        assert_eq!(r8[0].target_sets, Some(2));
        assert_eq!(r8[0].target_reps_text, "Tabata");
        assert!(!r8[0].is_weighted);
    }

    #[test]
    fn test_parse_synthetic_pdf_side_by_side_blocks_links_and_non_workout_skip() {
        let bytes = build_synthetic_pdf();
        let program = parse_time_hibrido_pdf(&bytes, "time-hibrido-test.pdf").unwrap();
        assert_eq!(program.templates.len(), 2);
        assert_eq!(program.total_weeks, 1);

        let treino_a = &program.templates[0];
        assert_eq!(treino_a.week_number, 1);
        assert_eq!(treino_a.code, "A");
        assert_eq!(treino_a.title, "PEITO, OMBRO E BÍCEPS");
        assert_eq!(treino_a.blocks.len(), 4);

        let b3 = &treino_a.blocks[2];
        let b4 = &treino_a.blocks[3];
        assert_eq!(b3.block_number, 3);
        assert_eq!(b4.block_number, 4);
        assert_eq!(b3.exercises[0].display_name, "SUPINO INCLINADO C/ HALTERES");
        assert_eq!(b3.exercises[0].video_url.as_deref(), Some("https://youtu.be/supinoA"));
        assert_eq!(b4.exercises[0].display_name, "ELEVACÃO FRONTAL C/ HALTERES");
        assert_eq!(b4.exercises[0].video_url.as_deref(), Some("https://youtu.be/elevacaoA"));

        let treino_b = &program.templates[1];
        assert_eq!(treino_b.code, "B");
        assert_eq!(treino_b.blocks.len(), 2);
        let b1 = &treino_b.blocks[0];
        assert_eq!(b1.exercises.len(), 2);
        assert_eq!(b1.exercises[0].display_name, "FLEXIBILIDADE E MOBILIDADE INFERIORES");
        assert_eq!(b1.exercises[0].video_url.as_deref(), Some("https://youtu.be/mobB"));
        assert_eq!(b1.exercises[1].display_name, "AGACHAMENTO C/ PESO DO CORPO");
        assert_eq!(b1.exercises[1].video_url.as_deref(), Some("https://youtu.be/agachaB"));
    }

    #[test]
    fn test_parse_invalid_pdf_returns_error() {
        let err = parse_time_hibrido_pdf(b"not a pdf at all", "bad.pdf").unwrap_err();
        let msg = err.to_string().to_lowercase();
        assert!(msg.contains("pdf"), "expected clear pdf error, got: {msg}");
    }

    #[test]
    fn test_youtube_url_validation_rejects_malicious_schemes_and_hosts() {
        assert!(is_valid_youtube_url("https://youtu.be/abc123"));
        assert!(is_valid_youtube_url("https://www.youtube.com/watch?v=abc123"));
        assert!(is_valid_youtube_url("http://m.youtube.com/shorts/abc"));
        assert!(!is_valid_youtube_url("javascript:alert(1)//youtube.com"));
        assert!(!is_valid_youtube_url("https://evil.example/?r=youtube.com"));
        assert!(!is_valid_youtube_url("https://notyoutube.com/watch?v=1"));
        assert!(!is_valid_youtube_url("file:///etc/passwd#youtu.be"));
    }

    #[test]
    #[ignore]
    fn smoke_test_local_pdf_from_env() {
        let path = std::env::var("TIME_HIBRIDO_LOCAL_PDF")
            .expect("set TIME_HIBRIDO_LOCAL_PDF to run local smoke check");
        let bytes = std::fs::read(&path).expect("read local pdf");
        let prog = parse_time_hibrido_pdf(&bytes, "local.pdf").expect("parse local pdf");
        assert_eq!(prog.total_weeks, 12);
        assert_eq!(prog.templates.len(), 36);
        assert!(prog.youtube_links_count > 100);
        assert!(prog.warnings.is_empty());
        for t in &prog.templates {
            assert!((6..=9).contains(&t.blocks.len()));
            for b in &t.blocks {
                assert!(!b.exercises.is_empty());
            }
        }
    }
}
