pub mod accounts;
pub mod ai_chat;
pub mod assets_budgets;
pub mod audit;
pub mod auth;
pub mod banking;
pub mod commercial;
pub mod currencies;
pub mod documents;
pub mod error_logs;
pub mod health;
pub mod integrations;
pub mod inventory;
pub mod journals;
pub mod ledger;
pub mod mcp_tokens;
pub mod openapi;
pub mod organizations;
pub mod payables;
pub mod payroll;
pub mod periods;
pub mod rbac;
pub mod receivables;
pub mod recurring;
pub mod reports;
pub mod taxation;
pub mod tenants;
pub mod vouchers;
pub mod zoho_suite;

use axum::{
    http::{header, HeaderValue, Method},
    middleware,
    routing::{get, post},
    Router,
};
use tower_http::{
    cors::CorsLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::config::AppConfig;
use crate::mcp::server::handle_http_mcp;
use crate::middleware::{auth::AppState, error_log::error_capture_middleware};

/// Builds the full Axum application router (shared between main server and integration tests).
pub fn build_router(state: AppState, config: &AppConfig) -> Router {
    let origins: Vec<HeaderValue> = config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let cors = if origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::HeaderName::from_static("x-source-interface"),
                header::HeaderName::from_static("x-mcp-client"),
                header::HeaderName::from_static("x-request-id"),
            ])
    };

    let api_v1 = Router::new()
        // Auth
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route(
            "/auth/me/preferences",
            axum::routing::patch(auth::update_preferences),
        )
        // Tenants
        .route(
            "/tenants/current",
            get(tenants::get_current).patch(tenants::update_current),
        )
        .route(
            "/tenants/current/users",
            get(tenants::list_members).post(tenants::add_member),
        )
        // Organizations
        .route(
            "/organizations",
            get(organizations::list).post(organizations::create),
        )
        .route(
            "/organizations/{id}",
            get(organizations::get).patch(organizations::update),
        )
        .route("/organizations/{id}/archive", post(organizations::archive))
        .route(
            "/organizations/{id}/settings",
            get(organizations::get_settings).patch(organizations::update_settings),
        )
        // Chart of Accounts (Phase 2)
        .route(
            "/organizations/{org_id}/accounts",
            get(accounts::list).post(accounts::create),
        )
        .route(
            "/organizations/{org_id}/accounts/template",
            post(accounts::apply_template),
        )
        .route(
            "/organizations/{org_id}/accounts/hierarchy",
            get(accounts::hierarchy),
        )
        .route(
            "/organizations/{org_id}/accounts/{account_id}",
            get(accounts::get).patch(accounts::update),
        )
        .route(
            "/organizations/{org_id}/accounts/{account_id}/archive",
            post(accounts::archive),
        )
        .route(
            "/organizations/{org_id}/accounts/{account_id}/balance",
            get(accounts::balance),
        )
        // Accounting Periods (Phase 2)
        .route(
            "/organizations/{org_id}/periods",
            get(periods::list).post(periods::create),
        )
        .route(
            "/organizations/{org_id}/periods/generate-fiscal-year",
            post(periods::generate_fiscal_year),
        )
        .route(
            "/organizations/{org_id}/periods/{period_id}/lock",
            post(periods::lock),
        )
        .route(
            "/organizations/{org_id}/periods/{period_id}/close",
            post(periods::close),
        )
        .route(
            "/organizations/{org_id}/periods/{period_id}/reopen",
            post(periods::reopen),
        )
        // Journal Entries (Phase 2)
        .route(
            "/organizations/{org_id}/journals",
            get(journals::list).post(journals::create),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}",
            get(journals::get)
                .patch(journals::update)
                .delete(journals::delete_draft),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/validate",
            post(journals::validate),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/submit",
            post(journals::submit),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/approve",
            post(journals::approve),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/post",
            post(journals::post_journal),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/reverse",
            post(journals::reverse),
        )
        // General Ledger & Trial Balance (Phase 2)
        .route("/organizations/{org_id}/ledger", get(ledger::list_entries))
        .route(
            "/organizations/{org_id}/ledger/trial-balance",
            get(ledger::trial_balance),
        )
        .route(
            "/organizations/{org_id}/ledger/summary",
            get(ledger::summary),
        )
        // Currencies & FX (Phase 5)
        .route("/currencies", get(organizations::list_currencies))
        .route(
            "/organizations/{org_id}/currencies/exchange-rates",
            get(currencies::list_rates).post(currencies::set_rate),
        )
        .route(
            "/organizations/{org_id}/currencies/exchange-rates/lookup",
            get(currencies::lookup_rate),
        )
        .route(
            "/organizations/{org_id}/currencies/convert",
            post(currencies::convert),
        )
        .route(
            "/organizations/{org_id}/currencies/revaluations",
            get(currencies::list_revaluations),
        )
        .route(
            "/organizations/{org_id}/currencies/revalue",
            post(currencies::revalue),
        )
        // Accounts Receivable: Customers & Invoices (Phase 4)
        .route(
            "/organizations/{org_id}/customers",
            get(receivables::list_customers).post(receivables::create_customer),
        )
        .route(
            "/organizations/{org_id}/customers/{customer_id}",
            get(receivables::get_customer).patch(receivables::update_customer),
        )
        .route(
            "/organizations/{org_id}/invoices",
            get(receivables::list_invoices).post(receivables::create_invoice),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}",
            get(receivables::get_invoice).patch(receivables::update_invoice),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}/approve",
            post(receivables::approve_invoice),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}/send",
            post(receivables::send_invoice),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}/payments",
            post(receivables::record_payment),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}/cancel",
            post(receivables::cancel_invoice),
        )
        .route(
            "/organizations/{org_id}/invoices/{invoice_id}/pdf",
            get(receivables::export_invoice_pdf),
        )
        .route(
            "/organizations/{org_id}/receivables/aging",
            get(receivables::get_ar_aging),
        )
        .route(
            "/organizations/{org_id}/customers/{customer_id}/statement",
            get(receivables::get_customer_statement),
        )
        // Commercial: Sales Quotes, Purchase Orders, Credit Notes (Milestone 1)
        .route(
            "/organizations/{org_id}/quotes",
            get(commercial::list_quotes).post(commercial::create_quote),
        )
        .route(
            "/organizations/{org_id}/quotes/{quote_id}",
            get(commercial::get_quote),
        )
        .route(
            "/organizations/{org_id}/quotes/{quote_id}/send",
            post(commercial::send_quote),
        )
        .route(
            "/organizations/{org_id}/quotes/{quote_id}/accept",
            post(commercial::accept_quote),
        )
        .route(
            "/organizations/{org_id}/quotes/{quote_id}/decline",
            post(commercial::decline_quote),
        )
        .route(
            "/organizations/{org_id}/quotes/{quote_id}/convert",
            post(commercial::convert_quote_to_invoice),
        )
        .route(
            "/organizations/{org_id}/purchase-orders",
            get(commercial::list_purchase_orders).post(commercial::create_purchase_order),
        )
        .route(
            "/organizations/{org_id}/purchase-orders/{po_id}",
            get(commercial::get_purchase_order),
        )
        .route(
            "/organizations/{org_id}/purchase-orders/{po_id}/approve",
            post(commercial::approve_purchase_order),
        )
        .route(
            "/organizations/{org_id}/purchase-orders/{po_id}/cancel",
            post(commercial::cancel_purchase_order),
        )
        .route(
            "/organizations/{org_id}/purchase-orders/{po_id}/convert",
            post(commercial::convert_po_to_bill),
        )
        .route(
            "/organizations/{org_id}/credit-notes",
            get(commercial::list_credit_notes).post(commercial::create_credit_note),
        )
        .route(
            "/organizations/{org_id}/credit-notes/{credit_note_id}",
            get(commercial::get_credit_note),
        )
        .route(
            "/organizations/{org_id}/credit-notes/{credit_note_id}/approve",
            post(commercial::approve_credit_note),
        )
        .route(
            "/organizations/{org_id}/credit-notes/{credit_note_id}/apply",
            post(commercial::apply_credit_note),
        )
        .route(
            "/organizations/{org_id}/credit-notes/{credit_note_id}/void",
            post(commercial::void_credit_note),
        )
        .route(
            "/organizations/{org_id}/debit-notes",
            get(commercial::list_debit_notes).post(commercial::create_debit_note),
        )
        .route(
            "/organizations/{org_id}/debit-notes/{debit_note_id}",
            get(commercial::get_debit_note),
        )
        .route(
            "/organizations/{org_id}/debit-notes/{debit_note_id}/approve",
            post(commercial::approve_debit_note),
        )
        .route(
            "/organizations/{org_id}/debit-notes/{debit_note_id}/apply",
            post(commercial::apply_debit_note),
        )
        .route(
            "/organizations/{org_id}/debit-notes/{debit_note_id}/void",
            post(commercial::void_debit_note),
        )
        // Vouchers: Unified Payments & Receipts
        .route(
            "/organizations/{org_id}/payments",
            get(vouchers::list_payments).post(vouchers::create_payment),
        )
        // Accounts Payable: Suppliers & Bills (Phase 4)
        .route(
            "/organizations/{org_id}/suppliers",
            get(payables::list_suppliers).post(payables::create_supplier),
        )
        .route(
            "/organizations/{org_id}/suppliers/{supplier_id}",
            get(payables::get_supplier).patch(payables::update_supplier),
        )
        .route(
            "/organizations/{org_id}/bills",
            get(payables::list_bills).post(payables::create_bill),
        )
        .route(
            "/organizations/{org_id}/bills/{bill_id}",
            get(payables::get_bill).patch(payables::update_bill),
        )
        .route(
            "/organizations/{org_id}/bills/{bill_id}/approve",
            post(payables::approve_bill),
        )
        .route(
            "/organizations/{org_id}/bills/{bill_id}/payments",
            post(payables::pay_bill),
        )
        .route(
            "/organizations/{org_id}/bills/{bill_id}/cancel",
            post(payables::cancel_bill),
        )
        .route(
            "/organizations/{org_id}/payables/aging",
            get(payables::get_ap_aging),
        )
        .route(
            "/organizations/{org_id}/suppliers/{supplier_id}/statement",
            get(payables::get_supplier_statement),
        )
        // Banking & Reconciliation (Phase 4)
        .route(
            "/organizations/{org_id}/bank-accounts",
            get(banking::list_bank_accounts).post(banking::create_bank_account),
        )
        .route(
            "/organizations/{org_id}/bank-accounts/{bank_account_id}/transactions",
            get(banking::list_transactions),
        )
        .route(
            "/organizations/{org_id}/bank-accounts/{bank_account_id}/transactions/import",
            post(banking::import_transactions),
        )
        .route(
            "/organizations/{org_id}/bank-accounts/{bank_account_id}/apply-rules",
            post(banking::apply_bank_rules),
        )
        .route(
            "/organizations/{org_id}/bank-rules",
            get(banking::list_bank_rules).post(banking::create_bank_rule),
        )
        .route(
            "/organizations/{org_id}/bank-rules/{rule_id}",
            axum::routing::delete(banking::delete_bank_rule),
        )
        // Recurring Invoices & Bills (Milestone 3)
        .route(
            "/organizations/{org_id}/recurring-templates",
            get(recurring::list_templates).post(recurring::create_template),
        )
        .route(
            "/organizations/{org_id}/recurring-templates/run-due",
            post(recurring::run_due_templates),
        )
        .route(
            "/organizations/{org_id}/recurring-templates/{template_id}",
            axum::routing::delete(recurring::delete_template),
        )
        .route(
            "/organizations/{org_id}/recurring-templates/{template_id}/toggle",
            post(recurring::toggle_template),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations",
            get(banking::list_reconciliations).post(banking::start_reconciliation),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}",
            get(banking::get_reconciliation),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/auto-match",
            post(banking::auto_match),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/match",
            post(banking::match_item),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/matches/{match_id}",
            axum::routing::delete(banking::unmatch_item),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/adjustments",
            post(banking::record_adjustment),
        )
        .route(
            "/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/complete",
            post(banking::complete_reconciliation),
        )
        // Financial Reports & Exports (Phase 3)
        .route(
            "/organizations/{org_id}/reports/profit-and-loss",
            get(reports::profit_and_loss),
        )
        .route(
            "/organizations/{org_id}/reports/balance-sheet",
            get(reports::balance_sheet),
        )
        .route(
            "/organizations/{org_id}/reports/cash-flow",
            get(reports::cash_flow),
        )
        .route(
            "/organizations/{org_id}/reports/cash-flow-forecast",
            get(reports::cash_flow_forecast),
        )
        .route(
            "/organizations/{org_id}/reports/tag-pnl",
            get(reports::tag_pnl_summary),
        )
        // Milestone A: Reporting Tags, Module Locks, Recurring Journals, Bulk Reclassify, CSV Importer
        .route(
            "/organizations/{org_id}/reporting-tags",
            get(zoho_suite::list_reporting_tags).post(zoho_suite::create_reporting_tag),
        )
        .route(
            "/organizations/{org_id}/reporting-tags/{tag_id}/values",
            post(zoho_suite::add_reporting_tag_value),
        )
        .route(
            "/organizations/{org_id}/journals/{journal_id}/tags",
            get(zoho_suite::get_journal_tags).post(zoho_suite::assign_journal_tags),
        )
        .route(
            "/organizations/{org_id}/module-locks",
            get(zoho_suite::list_module_locks).post(zoho_suite::set_module_lock),
        )
        .route(
            "/organizations/{org_id}/recurring-journals",
            get(recurring::list_recurring_journals).post(recurring::create_recurring_journal),
        )
        .route(
            "/organizations/{org_id}/accounts/bulk-recategorize",
            post(zoho_suite::bulk_recategorize),
        )
        .route(
            "/organizations/{org_id}/import/preview",
            post(zoho_suite::preview_csv_import),
        )
        .route(
            "/organizations/{org_id}/import/execute",
            post(zoho_suite::execute_csv_import),
        )
        // Milestone B: Price Lists, Inventory Adjustments, Expense Claims & Billables
        .route(
            "/organizations/{org_id}/price-lists",
            get(zoho_suite::list_price_lists).post(zoho_suite::create_price_list),
        )
        .route(
            "/organizations/{org_id}/price-lists/{price_list_id}/resolve",
            get(zoho_suite::resolve_price_list_item),
        )
        .route(
            "/organizations/{org_id}/inventory/adjustments",
            get(zoho_suite::list_inventory_adjustments)
                .post(zoho_suite::create_inventory_adjustment),
        )
        .route(
            "/organizations/{org_id}/expense-claims",
            get(zoho_suite::list_expense_claims).post(zoho_suite::create_expense_claim),
        )
        .route(
            "/organizations/{org_id}/expense-claims/{claim_id}/approve",
            post(zoho_suite::approve_expense_claim),
        )
        .route(
            "/organizations/{org_id}/expense-claims/{claim_id}/reimburse",
            post(zoho_suite::reimburse_expense_claim),
        )
        .route(
            "/organizations/{org_id}/expense-claims/{claim_id}/convert-to-invoice",
            post(zoho_suite::bill_expense_claim),
        )
        // Milestone C: Projects & Time Tracking, Sales Orders, Delivery Challans, Retainers
        .route(
            "/organizations/{org_id}/projects",
            get(zoho_suite::list_projects).post(zoho_suite::create_project),
        )
        .route(
            "/organizations/{org_id}/projects/{project_id}/time-entries",
            get(zoho_suite::list_time_entries).post(zoho_suite::log_time_entry),
        )
        .route(
            "/organizations/{org_id}/projects/{project_id}/profitability",
            get(zoho_suite::get_project_profitability),
        )
        .route(
            "/organizations/{org_id}/projects/{project_id}/bill-time",
            post(zoho_suite::bill_project_time),
        )
        .route(
            "/organizations/{org_id}/sales-orders",
            get(zoho_suite::list_sales_orders).post(zoho_suite::create_sales_order),
        )
        .route(
            "/organizations/{org_id}/sales-orders/{so_id}/confirm",
            post(zoho_suite::confirm_sales_order),
        )
        .route(
            "/organizations/{org_id}/sales-orders/{so_id}/convert",
            post(zoho_suite::convert_sales_order),
        )
        .route(
            "/organizations/{org_id}/delivery-challans",
            get(zoho_suite::list_delivery_challans).post(zoho_suite::create_delivery_challan),
        )
        .route(
            "/organizations/{org_id}/delivery-challans/{challan_id}/dispatch",
            post(zoho_suite::dispatch_delivery_challan),
        )
        .route(
            "/organizations/{org_id}/delivery-challans/{challan_id}/convert",
            post(zoho_suite::convert_delivery_challan),
        )
        .route(
            "/organizations/{org_id}/retainer-invoices",
            get(zoho_suite::list_retainers).post(zoho_suite::create_retainer),
        )
        .route(
            "/organizations/{org_id}/retainer-invoices/{retainer_id}/collect",
            post(zoho_suite::collect_retainer),
        )
        .route(
            "/organizations/{org_id}/retainer-invoices/{retainer_id}/apply",
            post(zoho_suite::apply_retainer),
        )
        // Milestone D: Workflows, Scheduled Reports, Portals, India Compliance
        .route(
            "/organizations/{org_id}/workflows",
            get(zoho_suite::list_workflow_rules).post(zoho_suite::create_workflow_rule),
        )
        .route(
            "/organizations/{org_id}/workflows/{rule_id}/execute",
            post(zoho_suite::execute_workflow_rule),
        )
        .route(
            "/organizations/{org_id}/scheduled-reports",
            get(zoho_suite::list_scheduled_reports).post(zoho_suite::create_scheduled_report),
        )
        .route(
            "/organizations/{org_id}/scheduled-reports/run-due",
            post(zoho_suite::run_scheduled_reports),
        )
        .route(
            "/organizations/{org_id}/portals",
            get(zoho_suite::list_portal_tokens).post(zoho_suite::create_portal_token),
        )
        .route(
            "/organizations/{org_id}/portals/{token_id}/revoke",
            post(zoho_suite::revoke_portal_token),
        )
        .route("/portal/{token}", get(zoho_suite::get_portal_workspace))
        .route(
            "/portal/{token}/comments",
            post(zoho_suite::portal_add_comment),
        )
        .route(
            "/portal/{token}/quotes/{quote_id}/accept",
            post(zoho_suite::portal_accept_quote),
        )
        .route(
            "/portal/{token}/pay-invoice",
            post(zoho_suite::portal_pay_invoice),
        )
        .route(
            "/portal/{token}/upload-bill",
            post(zoho_suite::portal_upload_bill),
        )
        .route(
            "/tax/india/tds-sections",
            get(zoho_suite::list_tds_sections),
        )
        .route(
            "/organizations/{org_id}/india/tds",
            get(zoho_suite::list_tds_deductions).post(zoho_suite::deduct_tds),
        )
        .route(
            "/organizations/{org_id}/india/tds/{tds_id}/deposit",
            post(zoho_suite::deposit_tds_challan),
        )
        .route(
            "/organizations/{org_id}/india/gstr2b",
            get(zoho_suite::list_gstr2b),
        )
        .route(
            "/organizations/{org_id}/india/gstr2b/reconcile",
            post(zoho_suite::reconcile_gstr2b),
        )
        .route(
            "/organizations/{org_id}/india/einvoices",
            get(zoho_suite::list_einvoices),
        )
        .route(
            "/organizations/{org_id}/india/einvoices/generate",
            post(zoho_suite::generate_einvoice),
        )
        // Fixed Assets & Budgets (Milestone 4)
        .route(
            "/organizations/{org_id}/fixed-assets",
            get(assets_budgets::list_assets).post(assets_budgets::register_asset),
        )
        .route(
            "/organizations/{org_id}/fixed-assets/summary",
            get(assets_budgets::get_assets_summary),
        )
        .route(
            "/organizations/{org_id}/fixed-assets/depreciate",
            post(assets_budgets::run_depreciation),
        )
        .route(
            "/organizations/{org_id}/fixed-assets/{asset_id}",
            get(assets_budgets::get_asset),
        )
        .route(
            "/organizations/{org_id}/fixed-assets/{asset_id}/dispose",
            post(assets_budgets::dispose_asset),
        )
        .route(
            "/organizations/{org_id}/budgets",
            get(assets_budgets::list_budgets).post(assets_budgets::create_budget),
        )
        .route(
            "/organizations/{org_id}/budgets/{budget_id}",
            get(assets_budgets::get_budget),
        )
        .route(
            "/organizations/{org_id}/budgets/{budget_id}/vs-actual",
            get(assets_budgets::budget_vs_actual),
        )
        // Documents & OCR (Phase 6)
        .route(
            "/organizations/{org_id}/documents",
            get(documents::list_documents).post(documents::upload_document),
        )
        .route(
            "/organizations/{org_id}/documents/{document_id}",
            get(documents::get_document),
        )
        .route(
            "/organizations/{org_id}/documents/{document_id}/download",
            get(documents::download_document),
        )
        .route(
            "/organizations/{org_id}/documents/{document_id}/process",
            post(documents::process_ocr),
        )
        .route(
            "/organizations/{org_id}/documents/{document_id}/extraction",
            axum::routing::patch(documents::correct_extraction),
        )
        .route(
            "/organizations/{org_id}/documents/{document_id}/create-bill",
            post(documents::create_bill_from_document),
        )
        .route(
            "/organizations/{org_id}/reports/ledger-activity",
            get(reports::ledger_activity),
        )
        .route(
            "/organizations/{org_id}/reports/export",
            get(reports::export_report),
        )
        // External Accounting Integrations (Phase 7)
        .route("/integrations/providers", get(integrations::list_providers))
        .route(
            "/organizations/{org_id}/integrations",
            get(integrations::list_integrations).post(integrations::connect_integration),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}",
            get(integrations::get_integration),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/disconnect",
            post(integrations::disconnect_integration),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/ai-permissions",
            axum::routing::patch(integrations::update_ai_permissions),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/oauth/authorize-url",
            post(integrations::build_authorize_url),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/oauth/callback",
            post(integrations::oauth_callback),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/test",
            post(integrations::test_connection),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/remote",
            get(integrations::remote_read).post(integrations::remote_write),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/sync",
            post(integrations::run_sync),
        )
        .route(
            "/organizations/{org_id}/integrations/{integration_id}/mappings",
            get(integrations::list_mappings).post(integrations::upsert_mapping),
        )
        // Inventory
        .route(
            "/organizations/{org_id}/inventory/items",
            get(inventory::list_items).post(inventory::create_item),
        )
        .route(
            "/organizations/{org_id}/inventory/valuation",
            get(inventory::get_valuation),
        )
        .route(
            "/organizations/{org_id}/inventory/movements",
            get(inventory::list_movements),
        )
        .route(
            "/organizations/{org_id}/inventory/items/{item_id}/movements",
            post(inventory::record_movement),
        )
        // Payroll
        .route(
            "/organizations/{org_id}/payroll/employees",
            get(payroll::list_employees).post(payroll::create_employee),
        )
        .route(
            "/organizations/{org_id}/payroll/summary",
            get(payroll::get_summary),
        )
        .route(
            "/organizations/{org_id}/payroll/employees/{employee_id}",
            axum::routing::put(payroll::update_employee),
        )
        .route(
            "/organizations/{org_id}/payroll/runs",
            get(payroll::list_runs).post(payroll::create_run),
        )
        .route(
            "/organizations/{org_id}/payroll/runs/{run_id}",
            get(payroll::get_run),
        )
        .route(
            "/organizations/{org_id}/payroll/runs/{run_id}/approve",
            post(payroll::approve_run),
        )
        .route(
            "/organizations/{org_id}/payroll/runs/{run_id}/pay",
            post(payroll::pay_run),
        )
        .route(
            "/organizations/{org_id}/payroll/runs/{run_id}/cancel",
            post(payroll::cancel_run),
        )
        // GST / VAT & Country Tax Compliance
        .route("/tax/regimes", get(taxation::list_country_templates))
        .route(
            "/organizations/{org_id}/tax/profile",
            get(taxation::get_org_regime_info),
        )
        .route(
            "/organizations/{org_id}/tax/summary",
            get(taxation::get_summary),
        )
        .route(
            "/organizations/{org_id}/tax/codes",
            get(taxation::list_tax_codes).post(taxation::create_tax_code),
        )
        .route(
            "/organizations/{org_id}/tax/codes/{tax_id}",
            get(taxation::get_tax_code),
        )
        .route(
            "/organizations/{org_id}/tax/codes/{tax_id}/rates",
            post(taxation::add_rate_version),
        )
        .route(
            "/organizations/{org_id}/tax/bootstrap",
            post(taxation::bootstrap_country_taxes),
        )
        .route(
            "/organizations/{org_id}/tax/calculate",
            post(taxation::calculate_tax),
        )
        .route(
            "/organizations/{org_id}/tax/returns",
            get(taxation::list_returns).post(taxation::generate_return),
        )
        .route(
            "/organizations/{org_id}/tax/returns/{return_id}",
            get(taxation::get_return),
        )
        .route(
            "/organizations/{org_id}/tax/returns/{return_id}/file",
            post(taxation::file_return),
        )
        .route(
            "/organizations/{org_id}/tax/returns/{return_id}/settle",
            post(taxation::settle_return),
        )
        // RBAC
        .route("/rbac/roles", get(rbac::list_roles))
        .route("/rbac/permissions", get(rbac::list_permissions))
        // MCP Tokens
        .route(
            "/mcp-tokens",
            get(mcp_tokens::list).post(mcp_tokens::create),
        )
        .route("/mcp-tokens/{id}/revoke", post(mcp_tokens::revoke))
        // Audit Logs & Accountant Workbench
        .route("/audit-logs", get(audit::list))
        .route(
            "/organizations/{org_id}/audit/workbench",
            get(audit::get_workbench),
        )
        .route(
            "/organizations/{org_id}/audit/workpapers",
            get(audit::list_workpapers).post(audit::upsert_workpaper),
        )
        .route(
            "/organizations/{org_id}/audit/provenance",
            get(audit::trace_provenance),
        )
        .route(
            "/organizations/{org_id}/audit/export",
            get(audit::export_audit_pack),
        )
        // Error Logs
        .route("/error-logs", get(error_logs::list))
        .route("/error-logs/client", post(error_logs::ingest_client))
        .route("/error-logs/{id}/resolve", post(error_logs::resolve))
        // AI Assistant (OpenRouter Chat & Tool Execution)
        .route(
            "/organizations/{org_id}/ai/config",
            get(ai_chat::get_config).patch(ai_chat::update_config),
        )
        .route(
            "/organizations/{org_id}/ai/sessions",
            get(ai_chat::list_sessions),
        )
        .route(
            "/organizations/{org_id}/ai/sessions/{session_id}",
            get(ai_chat::get_session).delete(ai_chat::delete_session),
        )
        .route(
            "/organizations/{org_id}/ai/chat",
            post(ai_chat::send_message),
        );

    Router::new()
        .route("/health", get(health::liveness))
        .route("/ready", get(health::readiness))
        .route("/mcp", post(handle_http_mcp))
        .nest("/api/v1", api_v1)
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", openapi::ApiDoc::openapi()))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            error_capture_middleware,
        ))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
