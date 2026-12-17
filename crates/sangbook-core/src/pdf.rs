//! A small, dependency-free PDF 1.7 writer.
//!
//! It draws text in the standard Helvetica and Courier faces, lines,
//! rectangles and QR codes — everything the purchase forms, certification
//! packets and reports need — and produces files any viewer can print.
//! Coordinates are in millimetres from the **top-left** corner.

use std::fmt::Write as _;

pub const MM: f64 = 72.0 / 25.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn resource(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Mono => "F3",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color(pub f64, pub f64, pub f64);

impl Color {
    pub const BLACK: Color = Color(0.0, 0.0, 0.0);
    pub const INK: Color = Color(0.11, 0.15, 0.13);
    pub const MUTED: Color = Color(0.40, 0.44, 0.42);
    pub const RULE: Color = Color(0.75, 0.78, 0.76);
    pub const FOREST: Color = Color(0.106, 0.302, 0.224);
    pub const BERRY: Color = Color(0.722, 0.165, 0.145);
    pub const TINT: Color = Color(0.94, 0.96, 0.94);
    pub const WHITE: Color = Color(1.0, 1.0, 1.0);

    /// Parses `#rrggbb`.
    pub fn hex(s: &str) -> Option<Color> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 {
            return None;
        }
        let c = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
        Some(Color(c(0)?, c(2)?, c(4)?))
    }
}

/// Helvetica advance widths (1/1000 em) for ASCII 32..=126, from the Adobe AFM.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278,
    278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722,
    667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556,
    556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333,
    333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722,
    667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611,
    611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Width of `text` in millimetres at `size` points.
pub fn text_width(text: &str, font: Font, size: f64) -> f64 {
    let units: u32 = text
        .chars()
        .map(|c| match font {
            Font::Mono => 600,
            Font::Regular | Font::Bold => {
                let table = if font == Font::Bold { &HELV_BOLD } else { &HELV };
                let code = c as u32;
                if (32..=126).contains(&code) {
                    table[(code - 32) as usize] as u32
                } else {
                    556
                }
            }
        })
        .sum();
    units as f64 / 1000.0 * size / MM
}

/// Shortens `text` with an ellipsis so it fits `max_mm`.
pub fn fit(text: &str, font: Font, size: f64, max_mm: f64) -> String {
    if text_width(text, font, size) <= max_mm {
        return text.to_string();
    }
    let mut out: String = text.to_string();
    while !out.is_empty() && text_width(&format!("{out}…"), font, size) > max_mm {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

/// Word-wraps `text` into lines no wider than `max_mm`.
pub fn wrap(text: &str, font: Font, size: f64, max_mm: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(&candidate, font, size) <= max_mm || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    lines
}

/// Encodes text for a WinAnsi string literal.
fn encode(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        let b: u8 = match c {
            '(' | ')' | '\\' => {
                out.push(b'\\');
                c as u8
            }
            '\n' | '\r' | '\t' => b' ',
            ' '..='~' => c as u8,
            '€' => 0x80,
            '‚' => 0x82,
            '„' => 0x84,
            '…' => 0x85,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '™' => 0x99,
            '✓' | '✔' => b'x',
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        };
        out.push(b);
    }
    out
}

fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

/// One page being drawn.
pub struct Page {
    pub width_mm: f64,
    pub height_mm: f64,
    ops: Vec<u8>,
}

impl Page {
    pub fn new(width_mm: f64, height_mm: f64) -> Self {
        Page { width_mm, height_mm, ops: Vec::new() }
    }

    pub fn letter() -> Self {
        Page::new(215.9, 279.4)
    }

    fn y(&self, y_mm: f64) -> f64 {
        (self.height_mm - y_mm) * MM
    }

    fn op(&mut self, s: &str) {
        self.ops.extend_from_slice(s.as_bytes());
        self.ops.push(b'\n');
    }

    /// Draws `text` with its baseline at `y_mm`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x_mm: f64, y_mm: f64, text: &str, font: Font, size: f64, color: Color, align: Align) {
        if text.is_empty() {
            return;
        }
        let w = text_width(text, font, size);
        let x = match align {
            Align::Left => x_mm,
            Align::Center => x_mm - w / 2.0,
            Align::Right => x_mm - w,
        };
        let mut s = String::new();
        let _ = write!(
            s,
            "BT {} {} {} rg /{} {} Tf {} {} Td (",
            num(color.0),
            num(color.1),
            num(color.2),
            font.resource(),
            num(size),
            num(x * MM),
            num(self.y(y_mm))
        );
        self.ops.extend_from_slice(s.as_bytes());
        self.ops.extend_from_slice(&encode(text));
        self.ops.extend_from_slice(b") Tj ET\n");
    }

    /// Left-aligned text in the ink colour.
    pub fn write(&mut self, x_mm: f64, y_mm: f64, text: &str, font: Font, size: f64) {
        self.text(x_mm, y_mm, text, font, size, Color::INK, Align::Left);
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width_pt: f64, color: Color) {
        let s = format!(
            "{} {} {} RG {} w {} {} m {} {} l S",
            num(color.0),
            num(color.1),
            num(color.2),
            num(width_pt),
            num(x1 * MM),
            num(self.y(y1)),
            num(x2 * MM),
            num(self.y(y2))
        );
        self.op(&s);
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, stroke: Option<(f64, Color)>, fill: Option<Color>) {
        let mut s = String::new();
        if let Some(f) = fill {
            let _ = write!(s, "{} {} {} rg ", num(f.0), num(f.1), num(f.2));
        }
        if let Some((lw, c)) = stroke {
            let _ = write!(s, "{} {} {} RG {} w ", num(c.0), num(c.1), num(c.2), num(lw));
        }
        let _ = write!(s, "{} {} {} {} re ", num(x * MM), num(self.y(y + h)), num(w * MM), num(h * MM));
        s.push_str(match (stroke.is_some(), fill.is_some()) {
            (true, true) => "B",
            (true, false) => "S",
            (false, true) => "f",
            (false, false) => "n",
        });
        self.op(&s);
    }

    /// Draws a QR code for `data`, `size_mm` square, top-left at (x, y).
    pub fn qr(&mut self, x: f64, y: f64, size_mm: f64, data: &str) {
        let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else { return };
        let n = code.width();
        let quiet = 2.0;
        let cell = size_mm / (n as f64 + 2.0 * quiet);
        let colors = code.to_colors();
        let mut s = String::from("0 0 0 rg ");
        for (i, c) in colors.iter().enumerate() {
            if *c == qrcode::Color::Dark {
                let cx = x + (quiet + (i % n) as f64) * cell;
                let cy = y + (quiet + (i / n) as f64) * cell;
                let _ = write!(s, "{} {} {} {} re ", num(cx * MM), num(self.y(cy + cell)), num(cell * MM + 0.01), num(cell * MM + 0.01));
            }
        }
        s.push('f');
        self.op(&s);
    }
}

/// A PDF document under construction.
pub struct Document {
    title: String,
    producer: String,
    pages: Vec<Page>,
}

impl Document {
    pub fn new(title: impl Into<String>) -> Self {
        Document { title: title.into(), producer: format!("Sangbook {}", crate::version::full()), pages: Vec::new() }
    }

    pub fn push(&mut self, page: Page) {
        self.pages.push(page);
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Serialises the document.
    pub fn finish(mut self) -> Vec<u8> {
        if self.pages.is_empty() {
            self.pages.push(Page::letter());
        }
        let n_pages = self.pages.len();
        // Object numbers: 1 catalog, 2 pages, 3-5 fonts, 6 info, then (page, content) pairs.
        let first_page_obj = 7;
        let mut objects: Vec<Vec<u8>> = Vec::new();
        let kids: Vec<String> = (0..n_pages).map(|i| format!("{} 0 R", first_page_obj + i * 2)).collect();
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
        for base in ["Helvetica", "Helvetica-Bold", "Courier"] {
            objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>").into_bytes());
        }
        let now = chrono::Utc::now().format("D:%Y%m%d%H%M%SZ").to_string();
        let mut info = b"<< /Title (".to_vec();
        info.extend(encode(&self.title));
        info.extend(b") /Producer (");
        info.extend(encode(&self.producer));
        info.extend(format!(") /CreationDate ({now}) >>").as_bytes());
        objects.push(info);
        for (i, p) in self.pages.iter().enumerate() {
            let content_obj = first_page_obj + i * 2 + 1;
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {} 0 R >>",
                    num(p.width_mm * MM),
                    num(p.height_mm * MM),
                    content_obj
                )
                .into_bytes(),
            );
            let mut stream = format!("<< /Length {} >>\nstream\n", p.ops.len()).into_bytes();
            stream.extend_from_slice(&p.ops);
            stream.extend_from_slice(b"\nendstream");
            objects.push(stream);
        }

        let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend(obj);
            out.extend(b"\nendobj\n");
        }
        let xref_at = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for off in offsets {
            out.extend(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{}\n%%EOF\n", objects.len() + 1, xref_at).as_bytes(),
        );
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Checks the cross-reference table points at every object header.
    pub fn assert_valid_pdf(bytes: &[u8]) {
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let marker = b"startxref\n";
        let at = bytes.windows(marker.len()).rposition(|w| w == marker).expect("startxref") + marker.len();
        let tail = std::str::from_utf8(&bytes[at..]).unwrap();
        let startxref: usize = tail.lines().next().unwrap().parse().unwrap();
        assert!(bytes[startxref..].starts_with(b"xref"));
        let table = std::str::from_utf8(&bytes[startxref..]).unwrap();
        let entries: Vec<&str> = table.lines().skip(3).take_while(|l| l.ends_with(" n ")).collect();
        assert!(!entries.is_empty());
        for (i, e) in entries.iter().enumerate() {
            let off: usize = e[..10].parse().unwrap();
            assert!(bytes[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "object {} offset", i + 1);
        }
    }

    #[test]
    fn writes_a_valid_document() {
        let mut doc = Document::new("Test (with parens)");
        let mut p = Page::letter();
        p.write(20.0, 20.0, "Ginseng purchase — 1.234 lb @ $608.00", Font::Bold, 14.0);
        p.text(100.0, 40.0, "Centered", Font::Regular, 10.0, Color::MUTED, Align::Center);
        p.line(20.0, 50.0, 190.0, 50.0, 0.5, Color::RULE);
        p.rect(20.0, 60.0, 50.0, 20.0, Some((0.5, Color::INK)), Some(Color::TINT));
        p.qr(150.0, 60.0, 30.0, "SANGBOOK|KY-2026-000001");
        doc.push(p);
        doc.push(Page::letter());
        assert_eq!(doc.page_count(), 2);
        let bytes = doc.finish();
        assert_valid_pdf(&bytes);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Count 2"));
        assert!(text.contains("Test \\(with parens\\)"));
    }

    #[test]
    fn measures_and_wraps() {
        // "Hello" in Helvetica 10pt = (722+556+222+222+556)/1000*10pt = 22.78pt
        assert!((text_width("Hello", Font::Regular, 10.0) - 22.78 / MM).abs() < 1e-6);
        let lines = wrap("one two three four five six", Font::Regular, 10.0, 20.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, Font::Regular, 10.0) <= 20.0 || !l.contains(' ')));
        let f = fit("A very long digger name that will not fit", Font::Regular, 10.0, 30.0);
        assert!(f.ends_with('…'));
        assert!(text_width(&f, Font::Regular, 10.0) <= 30.0);
        assert_eq!(encode("é–(x)"), vec![0xE9, 0x96, b'\\', b'(', b'x', b'\\', b')']);
    }
}
