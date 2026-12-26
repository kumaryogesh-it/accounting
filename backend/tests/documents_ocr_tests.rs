mod common;

use axum::http::StatusCode;
use base64::Engine as _;
use serde_json::{json, Value};

use accounting_backend::common::export::{render_pdf, ExportTable};
use common::{register_tenant_admin, send_json, setup_test_app};

async fn mcp_call(
    app: &axum::Router,
    token: &str,
    id: i64,
    tool: &str,
    args: Value,
) -> (StatusCode, Value) {
    send_json(
        app,
        "POST",
        "/mcp",
        Some(token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        })),
    )
    .await
}

#[tokio::test]
async fn test_ocr_pdf_and_invoice_extraction_to_bill_with_mcp_parity() {
    let (app, _pool) = setup_test_app().await;
    let (token_a, _, _) = register_tenant_admin(&app, "ocr_a", "ScanLedger Co A").await;
    let (token_b, _, _) = register_tenant_admin(&app, "ocr_b", "ScanLedger Co B").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "ScanLedger Operations",
            "code": "SCAN-US",
            "legal_name": "ScanLedger Operations Inc",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap();

    // -------------------------------------------------------------------------
    // 1. Upload PDF Invoice -> Pure-Rust PDF OCR -> Push Draft Bill to AP -> Approve -> Balanced TB
    // -------------------------------------------------------------------------
    let pdf_bytes = render_pdf(&ExportTable {
        title: "Vendor: Apex Logistics Express".to_string(),
        organization_label: "Tax ID: US-EIN-774411".to_string(),
        period_label: "Invoice #: ALX-2026-501".to_string(),
        currency_code: "USD".to_string(),
        generated_at: "Invoice Date: 2026-12-10".to_string(),
        headers: vec!["Description".to_string(), "Subtotal: 800.00".to_string()],
        rows: vec![
            vec!["Due Date: 2027-01-09".to_string(), "".to_string()],
            vec!["Subtotal: 800.00".to_string(), "".to_string()],
            vec!["Tax: 80.00".to_string(), "".to_string()],
            vec!["Total Due: 880.00".to_string(), "".to_string()],
        ],
    });
    let pdf_b64 = base64::engine::general_purpose::STANDARD.encode(&pdf_bytes);

    let (st, doc_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/documents", org_id),
        Some(&token_a),
        Some(json!({
            "file_name": "apex-logistics-501.pdf",
            "mime_type": "application/pdf",
            "content_base64": pdf_b64,
            "category": "supplier_invoice",
            "auto_process": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let doc_id = doc_res["document"]["id"].as_str().unwrap();
    assert_eq!(doc_res["document"]["ocr_status"], "extracted");
    assert_eq!(doc_res["document"]["ocr_engine"], "rust_pdf_text_v1");
    assert_eq!(doc_res["extraction"]["invoice_number"], "ALX-2026-501");
    assert_eq!(doc_res["extraction"]["total_amount"], "880.0000");

    // Push extracted document directly into Accounts Payable as a Draft Bill!
    let (st, pushed_bill) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/documents/{}/create-bill",
            org_id, doc_id
        ),
        Some(&token_a),
        Some(json!({ "auto_create_supplier": true })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let bill_id = pushed_bill["id"].as_str().unwrap();
    assert_eq!(pushed_bill["status"], "draft");
    assert_eq!(pushed_bill["total_amount"], "880.0000");
    assert_eq!(pushed_bill["supplier_invoice_number"], "ALX-2026-501");

    // Approve bill -> posts balanced Expense + Tax / AP journal
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bills/{}/approve", org_id, bill_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // -------------------------------------------------------------------------
    // 2. Upload Structured/Text Receipt & Test Duplicate Alert + Correct + Push via MCP
    // -------------------------------------------------------------------------
    let dup_txt = "\
Vendor: Apex Logistics Express
Invoice #: ALX-2026-501
Invoice Date: 2026-12-10
Currency: USD
Freight Surcharge | 1 | 200.00 | 200.00
Subtotal: 200.00
Total Due: 200.00
";
    let dup_b64 = base64::engine::general_purpose::STANDARD.encode(dup_txt.as_bytes());
    let (st, dup_doc) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/documents", org_id),
        Some(&token_a),
        Some(json!({
            "file_name": "dup-check.txt",
            "content_base64": dup_b64,
            "auto_process": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let dup_id = dup_doc["document"]["id"].as_str().unwrap();
    assert_eq!(dup_doc["document"]["duplicate_bill_id"], bill_id);
    assert!(dup_doc["extraction"]["matched_supplier_id"].is_string());

    // Correct invoice number via MCP & create second bill via MCP
    let (st, _) = mcp_call(
        &app,
        &token_a,
        1,
        "document_extract_fields",
        json!({
            "organization_id": org_id,
            "document_id": dup_id,
            "payload": { "invoice_number": "ALX-2026-502" }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, mcp_bill) = mcp_call(
        &app,
        &token_a,
        2,
        "document_create_bill",
        json!({ "organization_id": org_id, "document_id": dup_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_bill_json: Value =
        serde_json::from_str(mcp_bill["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(mcp_bill_json["supplier_invoice_number"], "ALX-2026-502");
    assert_eq!(mcp_bill_json["total_amount"], "200.0000");

    // -------------------------------------------------------------------------
    // 3. On macOS, verify Real Apple Vision Neural Engine PNG OCR end-to-end!
    // -------------------------------------------------------------------------
    if cfg!(target_os = "macos") {
        let png_path = std::env::temp_dir().join("test_ocr_invoice.png");
        let swift_make_png = format!(
            r#"
import AppKit
let size = NSSize(width: 800, height: 320)
let img = NSImage(size: size)
img.lockFocus()
NSColor.white.setFill()
NSRect(origin: .zero, size: size).fill()
let attrs: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: 22),
    .foregroundColor: NSColor.black
]
let txt = "Vendor: Vision Optics Hardware\nInvoice #: VOH-2026-77\nDate: 2026-12-14\nTotal Due: 540.00"
txt.draw(at: NSPoint(x: 30, y: 80), withAttributes: attrs)
img.unlockFocus()
if let tiff = img.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let png = rep.representation(using: .png, properties: [:]) {{
    try? png.write(to: URL(fileURLWithPath: "{}"))
}}
"#,
            png_path.display()
        );
        let ok = std::process::Command::new("swift")
            .arg("-")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                if let Some(stdin) = child.stdin.as_mut() {
                    let _ = stdin.write_all(swift_make_png.as_bytes());
                }
                child.wait()
            });
        if let Ok(status) = ok {
            if status.success() && png_path.exists() {
                if let Ok(png_bytes) = std::fs::read(&png_path) {
                    let png_b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
                    let (st_png, png_doc) = send_json(
                        &app,
                        "POST",
                        &format!("/api/v1/organizations/{}/documents", org_id),
                        Some(&token_a),
                        Some(json!({
                            "file_name": "vision-scan.png",
                            "mime_type": "image/png",
                            "content_base64": png_b64,
                            "auto_process": true
                        })),
                    )
                    .await;
                    assert_eq!(st_png, StatusCode::CREATED);
                    assert_eq!(
                        png_doc["document"]["ocr_engine"],
                        "apple_vision_vnrecognizetext_v1"
                    );
                    let text_up = png_doc["document"]["extracted_text"]
                        .as_str()
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    assert!(text_up.contains("VOH-2026-77") || text_up.contains("VISION"));
                }
                let _ = std::fs::remove_file(&png_path);
            }
        }
    }

    // -------------------------------------------------------------------------
    // 4. Trial balance & Tenant isolation
    // -------------------------------------------------------------------------
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], true);

    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/documents", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_ne!(st_iso, StatusCode::OK);
}
