use std::io::Write;

/// Tabular report document passed to CSV, XLSX, or PDF exporters.
pub struct ExportTable {
    pub title: String,
    pub organization_label: String,
    pub period_label: String,
    pub currency_code: String,
    pub generated_at: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Renders RFC 4180 CSV with metadata header comments and UTF-8 BOM.
pub fn render_csv(doc: &ExportTable) -> Vec<u8> {
    let mut out = String::from("\u{FEFF}");
    out.push_str(&format!("\"{}\"\n", escape_csv(&doc.title)));
    out.push_str(&format!(
        "\"Organization\",\"{}\"\n\"Period\",\"{}\"\n\"Currency\",\"{}\"\n\"Generated\",\"{}\"\n\n",
        escape_csv(&doc.organization_label),
        escape_csv(&doc.period_label),
        escape_csv(&doc.currency_code),
        escape_csv(&doc.generated_at),
    ));

    out.push_str(&join_csv_row(&doc.headers));
    out.push('\n');
    for row in &doc.rows {
        out.push_str(&join_csv_row(row));
        out.push('\n');
    }
    out.into_bytes()
}

fn escape_csv(s: &str) -> String {
    s.replace('"', "\"\"")
}

fn join_csv_row(cols: &[String]) -> String {
    cols.iter()
        .map(|c| format!("\"{}\"", escape_csv(c)))
        .collect::<Vec<_>>()
        .join(",")
}

/// Renders a clean, valid PDF 1.4 financial report document using pure Rust (no external dependencies).
pub fn render_pdf(doc: &ExportTable) -> Vec<u8> {
    let mut lines: Vec<String> = Vec::new();
    lines.push(doc.title.clone());
    lines.push(format!(
        "Organization: {} | Currency: {}",
        doc.organization_label, doc.currency_code
    ));
    lines.push(format!(
        "Period: {} | Generated: {}",
        doc.period_label, doc.generated_at
    ));
    lines.push("-".repeat(92));
    lines.push(format_fixed_row(&doc.headers));
    lines.push("-".repeat(92));
    for r in &doc.rows {
        lines.push(format_fixed_row(r));
    }

    // Build multi-page PDF content streams (48 lines per page on Letter 612x792)
    let page_chunks: Vec<&[String]> = lines.chunks(46).collect();
    let page_count = page_chunks.len().max(1);

    // Object numbering:
    // 1 = Catalog, 2 = Pages, 3 = Font (Courier), then for each page i: (4 + 2*i) = Page, (5 + 2*i) = Stream
    let mut objects: Vec<(usize, Vec<u8>)> = Vec::new();
    let page_ids: Vec<usize> = (0..page_count).map(|i| 4 + i * 2).collect();
    let kids_str = page_ids
        .iter()
        .map(|id| format!("{} 0 R", id))
        .collect::<Vec<_>>()
        .join(" ");

    objects.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    objects.push((
        2,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids_str, page_count
        )
        .into_bytes(),
    ));
    objects.push((
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_vec(),
    ));

    for (idx, chunk) in page_chunks.iter().enumerate() {
        let page_id = 4 + idx * 2;
        let stream_id = page_id + 1;

        let mut content = String::from("BT\n/F1 8.5 Tf\n36 756 Td\n13 TL\n");
        for (lidx, line) in chunk.iter().enumerate() {
            let escaped = escape_pdf_text(line);
            if lidx == 0 {
                content.push_str(&format!("({}) Tj\n", escaped));
            } else {
                content.push_str(&format!("T* ({}) Tj\n", escaped));
            }
        }
        content.push_str("ET\n");

        objects.push((
            page_id,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                stream_id
            )
            .into_bytes(),
        ));
        let stream_bytes = content.into_bytes();
        let mut stream_obj = format!("<< /Length {} >>\nstream\n", stream_bytes.len()).into_bytes();
        stream_obj.extend_from_slice(&stream_bytes);
        stream_obj.extend_from_slice(b"endstream");
        objects.push((stream_id, stream_obj));
    }

    let mut pdf = Vec::new();
    let _ = pdf.write_all(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: Vec<usize> = vec![0; objects.len() + 1];

    for (id, body) in &objects {
        offsets[*id] = pdf.len();
        let _ = writeln!(pdf, "{} 0 obj", id);
        pdf.extend_from_slice(body);
        let _ = write!(pdf, "\nendobj\n");
    }

    let xref_offset = pdf.len();
    let _ = write!(pdf, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for off in offsets.iter().skip(1) {
        let _ = writeln!(pdf, "{:010} 00000 n ", off);
    }
    let _ = write!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        objects.len() + 1,
        xref_offset
    );
    pdf
}

fn format_fixed_row(cols: &[String]) -> String {
    if cols.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (i, c) in cols.iter().enumerate() {
        let clean: String = c
            .chars()
            .map(|ch| {
                if ch.is_ascii() && !ch.is_control() {
                    ch
                } else {
                    ' '
                }
            })
            .collect();
        if i == 0 {
            out.push_str(&format!("{:<38}", truncate_chars(&clean, 37)));
        } else {
            out.push_str(&format!("{:>16}", truncate_chars(&clean, 15)));
        }
    }
    out
}

fn truncate_chars(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        s.to_string()
    } else {
        s.chars().take(max_len).collect()
    }
}

fn escape_pdf_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// Renders a valid Office Open XML (.xlsx) workbook using an uncompressed STORE ZIP archive in pure Rust.
pub fn render_xlsx(doc: &ExportTable) -> Vec<u8> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Report" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#;

    let wb_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#;

    let mut sheet_rows: Vec<Vec<String>> = vec![
        vec![doc.title.clone()],
        vec!["Organization".to_string(), doc.organization_label.clone()],
        vec!["Period".to_string(), doc.period_label.clone()],
        vec!["Currency".to_string(), doc.currency_code.clone()],
        vec!["Generated".to_string(), doc.generated_at.clone()],
        vec![],
        doc.headers.clone(),
    ];
    sheet_rows.extend(doc.rows.clone());

    let mut sheet_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r_idx, row) in sheet_rows.iter().enumerate() {
        sheet_xml.push_str(&format!("<row r=\"{}\">", r_idx + 1));
        for (c_idx, val) in row.iter().enumerate() {
            let cell_ref = format!("{}{}", col_letter(c_idx), r_idx + 1);
            if let Ok(num) = val.parse::<f64>() {
                if num.is_finite() && !val.trim().is_empty() && !val.starts_with('0')
                    || val == "0"
                    || val.starts_with("0.")
                {
                    sheet_xml.push_str(&format!(
                        "<c r=\"{}\"><v>{}</v></c>",
                        cell_ref,
                        escape_xml(val)
                    ));
                    continue;
                }
            }
            sheet_xml.push_str(&format!(
                "<c r=\"{}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                cell_ref,
                escape_xml(val)
            ));
        }
        sheet_xml.push_str("</row>");
    }
    sheet_xml.push_str("</sheetData></worksheet>");

    build_store_zip(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet_xml.as_bytes()),
    ])
}

fn col_letter(idx: usize) -> String {
    let mut n = idx + 1;
    let mut out = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        out.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    out
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn build_store_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let offset = zip.len() as u32;
        let crc = crc32_ieee(data);
        let len = data.len() as u32;
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Local file header
        zip.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
        zip.extend_from_slice(&0u16.to_le_bytes()); // flags
        zip.extend_from_slice(&0u16.to_le_bytes()); // compression 0 = STORE
        zip.extend_from_slice(&0u16.to_le_bytes()); // mod time
        zip.extend_from_slice(&0x5421u16.to_le_bytes()); // mod date
        zip.extend_from_slice(&crc.to_le_bytes());
        zip.extend_from_slice(&len.to_le_bytes());
        zip.extend_from_slice(&len.to_le_bytes());
        zip.extend_from_slice(&name_len.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // extra len
        zip.extend_from_slice(name_bytes);
        zip.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x5421u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = zip.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    zip.extend_from_slice(&central);

    // End of central directory record
    zip.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&count.to_le_bytes());
    zip.extend_from_slice(&count.to_le_bytes());
    zip.extend_from_slice(&cd_size.to_le_bytes());
    zip.extend_from_slice(&cd_offset.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip
}

/// Standard RFC 4648 Base64 encoder for binary PDF/XLSX MCP tool responses.
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_csv_pdf_and_xlsx_headers() {
        let doc = ExportTable {
            title: "Profit & Loss Statement".to_string(),
            organization_label: "Apex North America Inc. (APEX-US)".to_string(),
            period_label: "2026-01-01 to 2026-12-31".to_string(),
            currency_code: "USD".to_string(),
            generated_at: "2026-12-26T15:00:00Z".to_string(),
            headers: vec!["Account".to_string(), "Amount".to_string()],
            rows: vec![vec![
                "4010 Product Sales".to_string(),
                "10000.00".to_string(),
            ]],
        };

        let csv = String::from_utf8(render_csv(&doc)).unwrap();
        assert!(csv.contains("Profit & Loss Statement"));
        assert!(csv.contains("4010 Product Sales"));

        let pdf = render_pdf(&doc);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));

        let xlsx = render_xlsx(&doc);
        assert_eq!(&xlsx[0..4], &[0x50, 0x4B, 0x03, 0x04]); // PK\x03\x04 ZIP magic
    }
}
