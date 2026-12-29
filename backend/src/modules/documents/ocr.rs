use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::read::ZlibDecoder;
use serde::Deserialize;

use crate::common::error::AppError;

#[derive(Debug, Clone)]
pub struct OcrTextResult {
    pub engine: String,
    pub confidence: f64,
    pub text: String,
}

#[derive(Deserialize)]
struct AppleOcrJson {
    engine: String,
    confidence: f64,
    text: String,
}

/// Runs multi-engine document reading & OCR:
/// - Plain text / CSV / JSON: direct UTF-8 decoding
/// - PDF: pure-Rust PDF stream/text extraction (`flate2` + `BT..ET`), falling back to Apple Vision / PDFKit or `pdftotext` for scanned PDFs
/// - Images (PNG/JPG/TIFF/WEBP/HEIC): Apple Vision `VNRecognizeTextRequest` on macOS, or `tesseract` CLI on Linux
pub async fn run_ocr_on_bytes(
    file_path: &Path,
    mime_type: &str,
    bytes: &[u8],
) -> Result<OcrTextResult, AppError> {
    let ext = file_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // 1. Plain text / CSV / JSON
    if matches!(ext.as_str(), "txt" | "csv" | "json" | "tsv" | "md")
        || mime_type.starts_with("text/")
        || mime_type == "application/json"
    {
        let text = String::from_utf8_lossy(bytes).to_string();
        return Ok(OcrTextResult {
            engine: "utf8_text_parser_v1".to_string(),
            confidence: 0.99,
            text,
        });
    }

    // 2. PDF: pure-Rust text extraction first, fallback to Apple Vision PDFKit / pdftotext if image-only scan
    if ext == "pdf" || mime_type == "application/pdf" || bytes.starts_with(b"%PDF-") {
        let rust_text = extract_pdf_text_pure(bytes);
        if rust_text
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .count()
            >= 25
            && !rust_text.contains('\u{FFFD}')
        {
            return Ok(OcrTextResult {
                engine: "rust_pdf_text_v1".to_string(),
                confidence: 0.95,
                text: rust_text,
            });
        }

        // Fallback to Apple Vision + PDFKit on macOS for scanned image PDFs
        let path_buf = file_path.to_path_buf();
        if let Ok(Some(res)) = tokio::task::spawn_blocking(move || try_apple_vision_ocr(&path_buf))
            .await
            .map_err(|e| AppError::Internal(format!("OCR task failed: {}", e)))?
        {
            if !res.text.trim().is_empty() {
                return Ok(res);
            }
        }

        // Linux fallback (`pdftotext`)
        if let Ok(output) = Command::new("pdftotext").arg(file_path).arg("-").output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout).to_string();
                if !text.trim().is_empty() {
                    return Ok(OcrTextResult {
                        engine: "pdftotext_v1".to_string(),
                        confidence: 0.92,
                        text,
                    });
                }
            }
        }

        return Ok(OcrTextResult {
            engine: "rust_pdf_text_v1".to_string(),
            confidence: if rust_text.trim().is_empty() {
                0.1
            } else {
                0.6
            },
            text: rust_text,
        });
    }

    // 3. Raster Images (PNG, JPG, JPEG, WEBP, TIFF, HEIC): Apple Vision -> Tesseract CLI
    let path_buf = file_path.to_path_buf();
    if let Ok(Some(res)) = tokio::task::spawn_blocking(move || try_apple_vision_ocr(&path_buf))
        .await
        .map_err(|e| AppError::Internal(format!("OCR task failed: {}", e)))?
    {
        return Ok(res);
    }

    if let Ok(output) = Command::new("tesseract")
        .arg(file_path)
        .arg("stdout")
        .arg("--psm")
        .arg("6")
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            return Ok(OcrTextResult {
                engine: "tesseract_cli_v1".to_string(),
                confidence: 0.88,
                text,
            });
        }
    }

    Err(AppError::Validation(
        "Unable to OCR this binary image without Apple Vision or Tesseract installed on host"
            .to_string(),
    ))
}

fn find_apple_ocr_script() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("scripts/apple_ocr.swift"),
        PathBuf::from("../scripts/apple_ocr.swift"),
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../scripts/apple_ocr.swift"
        )),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn try_apple_vision_ocr(file_path: &Path) -> Result<Option<OcrTextResult>, AppError> {
    if !cfg!(target_os = "macos") {
        return Ok(None);
    }
    let Some(script_path) = find_apple_ocr_script() else {
        return Ok(None);
    };

    let compiled_bin = std::env::temp_dir().join("accounting_apple_ocr_v2");
    if !compiled_bin.exists() {
        let build = Command::new("swiftc")
            .arg("-O")
            .arg(&script_path)
            .arg("-o")
            .arg(&compiled_bin)
            .output();
        match build {
            Ok(out) if out.status.success() => {}
            _ => {
                // Fallback directly to swift interpreter if swiftc failed
                let out = Command::new("swift")
                    .arg(&script_path)
                    .arg(file_path)
                    .output();
                if let Ok(o) = out {
                    if o.status.success() {
                        if let Ok(parsed) = serde_json::from_slice::<AppleOcrJson>(&o.stdout) {
                            return Ok(Some(OcrTextResult {
                                engine: parsed.engine,
                                confidence: parsed.confidence,
                                text: parsed.text,
                            }));
                        }
                    }
                }
                return Ok(None);
            }
        }
    }

    let out = Command::new(&compiled_bin).arg(file_path).output();
    if let Ok(o) = out {
        if o.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<AppleOcrJson>(&o.stdout) {
                return Ok(Some(OcrTextResult {
                    engine: parsed.engine,
                    confidence: parsed.confidence,
                    text: parsed.text,
                }));
            }
        }
    }
    Ok(None)
}

/// Pure-Rust PDF text extractor supporting uncompressed content streams and `FlateDecode` zlib streams.
pub fn extract_pdf_text_pure(pdf_bytes: &[u8]) -> String {
    let mut chunks = Vec::new();
    // Search stream ... endstream blocks cleanly
    let mut pos = 0;
    while let Some(s_idx) = find_subsequence(&pdf_bytes[pos..], b"stream") {
        let stream_kw_end = pos + s_idx + 6;
        let data_start = if pdf_bytes.get(stream_kw_end) == Some(&b'\r')
            && pdf_bytes.get(stream_kw_end + 1) == Some(&b'\n')
        {
            stream_kw_end + 2
        } else if matches!(pdf_bytes.get(stream_kw_end), Some(b'\n' | b'\r')) {
            stream_kw_end + 1
        } else {
            pos = stream_kw_end;
            continue;
        };

        if let Some(e_rel) = find_subsequence(&pdf_bytes[data_start..], b"endstream") {
            let raw_stream = &pdf_bytes[data_start..data_start + e_rel];
            let decompressed = decompress_zlib_if_valid(raw_stream);
            let target = decompressed.as_deref().unwrap_or(raw_stream);
            let has_text_markers = find_subsequence(target, b"BT").is_some()
                && (find_subsequence(target, b"Tj").is_some()
                    || find_subsequence(target, b"TJ").is_some());
            if has_text_markers {
                let text_piece = extract_text_operators(target);
                if !text_piece.trim().is_empty() {
                    chunks.push(text_piece);
                }
            }
            pos = data_start + e_rel + 9;
        } else {
            break;
        }
    }

    if chunks.is_empty()
        && find_subsequence(pdf_bytes, b"BT").is_some()
        && (find_subsequence(pdf_bytes, b"Tj").is_some()
            || find_subsequence(pdf_bytes, b"TJ").is_some())
    {
        return extract_text_operators(pdf_bytes);
    }
    chunks.join("\n")
}

fn decompress_zlib_if_valid(raw: &[u8]) -> Option<Vec<u8>> {
    let trimmed = if raw.last() == Some(&b'\n') {
        &raw[..raw.len() - 1]
    } else {
        raw
    };
    let mut dec = ZlibDecoder::new(trimmed);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).ok().map(|_| out)
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_text_operators(content: &[u8]) -> String {
    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut i = 0;
    while i < content.len() {
        if content[i] == b'(' {
            i += 1;
            let mut literal = Vec::new();
            let mut depth = 1usize;
            while i < content.len() && depth > 0 {
                match content[i] {
                    b'\\' if i + 1 < content.len() => {
                        i += 1;
                        match content[i] {
                            b'n' => literal.push(b'\n'),
                            b'r' => literal.push(b'\r'),
                            b't' => literal.push(b'\t'),
                            c => literal.push(c),
                        }
                    }
                    b'(' => {
                        depth += 1;
                        literal.push(b'(');
                    }
                    b')' => {
                        depth -= 1;
                        if depth > 0 {
                            literal.push(b')');
                        }
                    }
                    c => literal.push(c),
                }
                i += 1;
            }
            let s = String::from_utf8_lossy(&literal);
            if s.contains('\u{FFFD}') {
                continue;
            }
            let cleaned: String = s
                .chars()
                .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                .collect();
            if !cleaned.trim().is_empty() {
                current_line.push_str(&cleaned);
            }
        } else if content[i..].starts_with(b"T*") || content[i..].starts_with(b"ET") {
            if !current_line.trim().is_empty() {
                lines.push(current_line.trim().to_string());
                current_line.clear();
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    if !current_line.trim().is_empty() {
        lines.push(current_line.trim().to_string());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::export::{render_pdf, ExportTable};

    #[test]
    fn extracts_text_from_generated_pdf_pure_rust() {
        let pdf = render_pdf(&ExportTable {
            title: "VENDOR INVOICE #INV-8842".to_string(),
            organization_label: "Acme Cloud Services LLC".to_string(),
            period_label: "Date: 2026-12-10".to_string(),
            currency_code: "USD".to_string(),
            generated_at: "2026-12-10".to_string(),
            headers: vec!["Item".to_string(), "Amount".to_string()],
            rows: vec![vec![
                "Kubernetes Cluster".to_string(),
                "1250.00".to_string(),
            ]],
        });
        let extracted = extract_pdf_text_pure(&pdf);
        assert!(extracted.contains("INV-8842"));
        assert!(extracted.contains("Acme Cloud Services LLC"));
        assert!(extracted.contains("1250.00"));
    }

    #[test]
    fn skips_binary_image_streams_in_scanned_pdf() {
        let mut pdf = b"%PDF-1.4\n1 0 obj\n<< /Subtype /Image /Length 80 >>\nstream\n".to_vec();
        pdf.extend_from_slice(b"\xff\xd8\xff\xe0(fake_jpeg_parentheses_with_ascii_letters_1234567890)\xff\xd9\n");
        pdf.extend_from_slice(b"endstream\nendobj\n%%EOF");
        let extracted = extract_pdf_text_pure(&pdf);
        assert!(extracted.trim().is_empty());
    }
}
