//! A printable strategy sheet as a single PDF page (T13). The board is drawn as vector shapes, so
//! the sheet stays sharp when printed and needs no image library. Text uses the standard Helvetica
//! fonts with ASCII only: other characters are replaced, so no font file is embedded.

use std::fmt::Write as _;

use serde_json::Value;

use crate::picture::{RasterImage, zlib};

/// A4 landscape, in points.
const PAGE_W: f64 = 842.0;
const PAGE_H: f64 = 595.0;
/// The board box on the page. Its width is the most it may take; its height follows the map's
/// aspect ratio (16:9 without a map picture) and is capped so the sheet stays on one page.
const BOARD_X: f64 = 40.0;
const BOARD_TOP: f64 = 120.0;
const BOARD_W: f64 = 520.0;
const BOARD_MAX_H: f64 = 435.0;
const KAPPA: f64 = 0.5523;

/// What the sheet shows. Notes are present only when the coach chose to include them.
pub struct SheetContent<'a> {
    /// Width divided by height of the map picture, or 16:9 without one. The board takes this shape.
    pub board_aspect: f64,
    /// Pictures drawn over the board, in order: the map first, then lineup pictures.
    pub images: &'a [PlacedImage],
    pub title: &'a str,
    pub map: &'a str,
    pub side: &'a str,
    pub objective: &'a str,
    pub note: Option<&'a str>,
    pub board: Option<&'a Value>,
    pub omitted: &'a [&'a str],
}

/// A picture placed on the board. `x` and `y` are its top-left corner and `w` its width, as
/// fractions of the board. Its height follows the picture's own shape.
pub struct PlacedImage {
    pub raster: RasterImage,
    pub x: f64,
    pub y: f64,
    pub w: f64,
}

/// Replaces anything outside printable ASCII and escapes PDF string delimiters.
pub fn pdf_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            ' '..='~' => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x67_a8_ff);
    (
        f64::from((v >> 16) & 0xff) / 255.0,
        f64::from((v >> 8) & 0xff) / 255.0,
        f64::from(v & 0xff) / 255.0,
    )
}

fn num(v: &Value, key: &str, fallback: f64) -> f64 {
    v.get(key)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .unwrap_or(fallback)
}

struct Canvas {
    ops: String,
}

impl Canvas {
    fn color(&mut self, hex: &str, stroke: bool) {
        let (r, g, b) = hex_rgb(hex);
        let op = if stroke { "RG" } else { "rg" };
        let _ = writeln!(self.ops, "{r:.3} {g:.3} {b:.3} {op}");
    }

    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str) {
        let font = if bold { "F2" } else { "F1" };
        let _ = writeln!(
            self.ops,
            "BT /{font} {size:.1} Tf {x:.2} {y:.2} Td ({}) Tj ET",
            pdf_text(s)
        );
    }

    fn circle(&mut self, cx: f64, cy: f64, r: f64) {
        let k = r * KAPPA;
        let _ = writeln!(self.ops, "{:.2} {:.2} m", cx + r, cy);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            cx + r,
            cy + k,
            cx + k,
            cy + r,
            cx,
            cy + r
        );
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            cx - k,
            cy + r,
            cx - r,
            cy + k,
            cx - r,
            cy
        );
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            cx - r,
            cy - k,
            cx - k,
            cy - r,
            cx,
            cy - r
        );
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c h",
            cx + k,
            cy - r,
            cx + r,
            cy - k,
            cx + r,
            cy
        );
    }
}

/// Builds the one-page PDF bytes. Pure: the caller decides what the sheet may contain.
pub fn strategy_sheet(content: &SheetContent<'_>) -> Vec<u8> {
    let mut c = Canvas { ops: String::new() };
    // The board keeps the map's shape and never grows past the page's free height.
    let aspect = if content.board_aspect.is_finite() {
        content.board_aspect.clamp(0.25, 4.0)
    } else {
        16.0 / 9.0
    };
    let bw = BOARD_W.min(BOARD_MAX_H * aspect);
    let bh = bw / aspect;
    let page = |x: f64, y: f64| (BOARD_X + x * bw, PAGE_H - BOARD_TOP - y * bh);

    // Heading and facts.
    c.color("#1a1d22", false);
    c.text(40.0, PAGE_H - 52.0, 18.0, true, content.title);
    let facts = format!("Map: {}   Side: {}", content.map, content.side);
    c.text(40.0, PAGE_H - 72.0, 11.0, false, &facts);
    c.text(
        40.0,
        PAGE_H - 88.0,
        11.0,
        false,
        &format!("Objective: {}", content.objective),
    );

    // Board frame and placeholder grid.
    c.color("#c9ced6", true);
    let _ = writeln!(c.ops, "0.75 w");
    let (fx, fy) = page(0.0, 0.0);
    let _ = writeln!(c.ops, "{fx:.2} {:.2} {bw:.2} {bh:.2} re S", fy - bh);

    // Pictures sit on the frame, under the grid and the board entities, as on screen.
    let mut image_refs: Vec<&RasterImage> = Vec::with_capacity(content.images.len());
    for (i, placed) in content.images.iter().enumerate() {
        let w = placed.w.clamp(0.0, 1.0) * bw;
        let h = w * f64::from(placed.raster.height) / f64::from(placed.raster.width.max(1));
        let (x0, top) = page(placed.x, placed.y);
        let _ = writeln!(
            c.ops,
            "q {w:.2} 0 0 {h:.2} {x0:.2} {:.2} cm /Im{} Do Q",
            top - h,
            i + 1
        );
        image_refs.push(&placed.raster);
    }
    c.color("#c9ced6", true);
    let _ = writeln!(c.ops, "0.75 w");
    let _ = writeln!(c.ops, "{fx:.2} {:.2} {bw:.2} {bh:.2} re S", fy - bh);
    c.color("#eef0f3", true);
    let _ = writeln!(c.ops, "0.4 w");
    for i in 1..4 {
        let t = f64::from(i) * 0.25;
        let (x0, y0) = page(t, 0.0);
        let (_, y1) = page(t, 1.0);
        let _ = writeln!(c.ops, "{x0:.2} {y0:.2} m {x0:.2} {y1:.2} l S");
        let (x2, y2) = page(0.0, t);
        let (x3, _) = page(1.0, t);
        let _ = writeln!(c.ops, "{x2:.2} {y2:.2} m {x3:.2} {y2:.2} l S");
    }

    let mut notes_y = PAGE_H - BOARD_TOP;
    if let Some(board) = content.board {
        let mut shown = 0;
        // Lines, then areas, then markers, so the markers sit on top.
        for line in board
            .get("lines")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (x0, y0) = page(num(&line["from"], "x", 0.0), num(&line["from"], "y", 0.0));
            let (x1, y1) = page(num(&line["to"], "x", 0.0), num(&line["to"], "y", 0.0));
            c.color(
                line.get("color")
                    .and_then(Value::as_str)
                    .unwrap_or("#e8eaed"),
                true,
            );
            let _ = writeln!(c.ops, "1.6 w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S");
            if line.get("arrow").and_then(Value::as_bool) == Some(true) {
                arrowhead(&mut c, (x0, y0), (x1, y1));
            }
            shown += 1;
        }
        for area in board
            .get("areas")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (cx, cy) = page(
                num(&area["center"], "x", 0.5),
                num(&area["center"], "y", 0.5),
            );
            let r = num(area, "radius", 0.05).clamp(0.0, 0.5) * bw;
            let color = area
                .get("color")
                .and_then(Value::as_str)
                .unwrap_or("#ffb74d");
            let estimated = area
                .get("ability")
                .and_then(|a| a.get("estimate"))
                .and_then(Value::as_bool)
                == Some(true);
            c.color(color, true);
            let dash = if estimated { "[4 3] 0 d" } else { "[] 0 d" };
            let _ = writeln!(c.ops, "1.2 w {dash}");
            c.circle(cx, cy, r);
            let _ = writeln!(c.ops, "S [] 0 d");
            let label = area.get("label").and_then(Value::as_str).unwrap_or("");
            let shown_label = if estimated {
                format!("{label} (est.)")
            } else {
                label.to_owned()
            };
            c.color("#1a1d22", false);
            c.text(cx - 40.0, cy - 3.0, 7.0, false, &shown_label);
            shown += 1;
        }
        for marker in board
            .get("markers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (x, y) = page(
                num(&marker["position"], "x", 0.5),
                num(&marker["position"], "y", 0.5),
            );
            c.color(
                marker
                    .get("color")
                    .and_then(Value::as_str)
                    .unwrap_or("#67a8ff"),
                false,
            );
            c.circle(x, y, 6.0);
            let _ = writeln!(c.ops, "f");
            c.color("#1a1d22", false);
            let label = marker.get("label").and_then(Value::as_str).unwrap_or("");
            c.text(x + 8.0, y - 3.0, 8.0, true, label);
            shown += 1;
        }
        if shown == 0 {
            c.color("#5c6370", false);
            c.text(
                BOARD_X + 12.0,
                PAGE_H - BOARD_TOP - 24.0,
                10.0,
                false,
                "No board items yet.",
            );
        }

        // Ability list in the right column.
        let abilities: Vec<&Value> = board
            .get("areas")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.get("ability"))
            .collect();
        let mut y = PAGE_H - BOARD_TOP;
        c.color("#1a1d22", false);
        c.text(590.0, y, 11.0, true, "Abilities");
        y -= 16.0;
        if abilities.is_empty() {
            c.color("#5c6370", false);
            c.text(590.0, y, 9.0, false, "None placed.");
            y -= 14.0;
        }
        for ab in abilities.iter().take(14) {
            let timing = match ab.get("durationMs").and_then(Value::as_i64) {
                Some(d) => format!("from {}s for {}s", secs(ab.get("delayMs")), secs_i(d)),
                None => format!("from {}s, duration unknown", secs(ab.get("delayMs"))),
            };
            let status = if ab.get("verified").and_then(Value::as_bool) == Some(true) {
                "verified"
            } else {
                "unverified"
            };
            let estimate = if ab.get("estimate").and_then(Value::as_bool) == Some(true) {
                ", estimate"
            } else {
                ""
            };
            let line = format!(
                "{} {}: {} ({}), {}",
                ab.get("agentName").and_then(Value::as_str).unwrap_or("?"),
                ab.get("slot").and_then(Value::as_str).unwrap_or("?"),
                ab.get("abilityName").and_then(Value::as_str).unwrap_or("?"),
                ab.get("patchLabel")
                    .and_then(Value::as_str)
                    .unwrap_or("no patch"),
                timing,
            );
            c.color("#1a1d22", false);
            for part in wrap(&line, 54).iter().take(3) {
                c.text(590.0, y, 8.0, false, part);
                y -= 10.0;
            }
            c.color("#5c6370", false);
            c.text(590.0, y, 7.5, false, &format!("{status}{estimate}"));
            y -= 14.0;
        }
        notes_y = y;
    }

    if let Some(note) = content.note {
        c.color("#1a1d22", false);
        c.text(590.0, notes_y - 6.0, 11.0, true, "Notes");
        let mut ny = notes_y - 22.0;
        for line in wrap(note, 70).iter().take(8) {
            c.color("#1a1d22", false);
            c.text(590.0, ny, 8.5, false, line);
            ny -= 11.0;
        }
    }

    c.color("#5c6370", false);
    let omitted = if content.omitted.is_empty() {
        "Nothing omitted.".to_owned()
    } else {
        format!("Left out: {}.", content.omitted.join(", "))
    };
    c.text(40.0, 40.0, 8.0, false, &omitted);
    c.text(
        40.0,
        28.0,
        8.0,
        false,
        if content.images.is_empty() {
            "Placeholder map grid. No licensed map art is included. Estimates are dashed."
        } else {
            "Map and lineup pictures are the coach's own files. Estimates are dashed."
        },
    );

    build_pdf(&c.ops, &image_refs)
}

fn arrowhead(c: &mut Canvas, from: (f64, f64), to: (f64, f64)) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (px, py) = (-uy, ux);
    let back = 8.0;
    let half = 4.0;
    let bx = to.0 - ux * back;
    let by = to.1 - uy * back;
    let _ = writeln!(
        c.ops,
        "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f",
        to.0,
        to.1,
        bx + px * half,
        by + py * half,
        bx - px * half,
        by - py * half
    );
}

fn secs(v: Option<&Value>) -> String {
    secs_i(v.and_then(Value::as_i64).unwrap_or(0))
}

fn secs_i(ms: i64) -> String {
    format!("{:.1}", ms as f64 / 1000.0)
}

/// Word wrap for the notes column. Long words are cut, so every line fits the column.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut cur = String::new();
        for word in paragraph.split_whitespace() {
            let mut w: String = word.chars().collect();
            while w.chars().count() > width {
                let head: String = w.chars().take(width).collect();
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                lines.push(head.clone());
                w = w.chars().skip(width).collect();
            }
            if cur.is_empty() {
                cur = w;
            } else if cur.chars().count() + 1 + w.chars().count() <= width {
                cur.push(' ');
                cur.push_str(&w);
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = w;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

/// Assembles the PDF file with a cross-reference table whose offsets are measured as written.
/// Builds the one-page PDF. Objects 1–6 are the catalogue, page, content and two fonts. Each
/// picture is an image object after them, with a separate soft mask when it has transparency.
fn build_pdf(content: &str, images: &[&RasterImage]) -> Vec<u8> {
    // Each object is its bytes without the `N 0 obj` wrapper.
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let mut xobjects = String::new();
    let mut image_objects: Vec<Vec<u8>> = Vec::new();
    for (i, raster) in images.iter().enumerate() {
        let mut smask = String::new();
        if let Some(alpha) = &raster.alpha {
            // The soft mask is an object of its own, placed before its colour image.
            let mask_no = 7 + image_objects.len();
            let data = zlib(alpha).unwrap_or_default();
            image_objects.push(stream_object(
                &format!(
                    "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>",
                    data.len(),
                    w = raster.width,
                    h = raster.height
                ),
                &data,
            ));
            smask = format!(" /SMask {mask_no} 0 R");
        }
        let colour_no = 7 + image_objects.len();
        let data = zlib(&raster.rgb).unwrap_or_default();
        image_objects.push(stream_object(
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{smask} /Length {} >>",
                data.len(),
                w = raster.width,
                h = raster.height
            ),
            &data,
        ));
        let _ = write!(xobjects, " /Im{} {colour_no} 0 R", i + 1);
    }
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    objects.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 5 0 R /F2 6 0 R >> /XObject <<{xobjects} >> >> /Contents 4 0 R >>"
        )
        .into_bytes(),
    );
    objects.push(stream_object(
        &format!("<< /Length {} >>", content.len()),
        content.as_bytes(),
    ));
    objects.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    objects.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    objects.extend(image_objects);

    // ASCII only: tools and the text checks read the header as text.
    let mut out: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// A stream object: its dictionary, then the bytes between `stream` and `endstream`.
fn stream_object(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = dict.as_bytes().to_vec();
    out.extend_from_slice(b"\nstream\n");
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}
