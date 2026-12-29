# Changelog

## [0.29.0] - SAP Business One Service Layer & SAP S/4HANA Cloud Finance Connectors (2026-12-29)

### Added & Upgraded
- **Migration `0030_add_sap_s4hana_connector.sql` & Enterprise SAP OData Connectors** ([model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/model.rs), [extended_connectors.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/extended_connectors.rs), [providers.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/providers.rs)):
  - Added dedicated **SAP S/4HANA Cloud Finance (`sap_s4hana`)** connector implementing SAP OData v2 (`d.results`) / v4 reads and writes across `API_GLACCOUNTINCHARTOFACCOUNTS_SRV`, `API_BUSINESS_PARTNER`, `API_BILLING_DOCUMENT_SRV`, `API_SUPPLIERINVOICE_PROCESS_SRV`, and `API_JOURNALENTRY_SRV` with automatic `sap-client` header injection.
  - Upgraded **SAP Business One Service Layer (`sap_business_one`)** from generic REST stubs to native B1 `/b1s/v2` Service Layer read/write payloads (`ChartOfAccounts`, `BusinessPartners`, `Invoices`, `PurchaseInvoices`, `JournalEntries` with automatic `B1S-CompanyDB` header support).
  - Seeded an SAP Business One demo sandbox preview in [demo/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/demo/service.rs) and added official SAP branding for `sap_s4hana` in [IntegrationLogo.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/IntegrationLogo.tsx) and `/integrations`.
- **Tests**: Updated [integrations_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/integrations_tests.rs) (all 17 platforms + SAP B1 invoice write & SAP S/4HANA journal write) and [IntegrationsPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.test.tsx).

## [0.28.0] - AI Chat Document Attachments, OCR Q&A & Push-to-Bill Execution (2026-12-29)

### Added
- **Migration `0029_ai_chat_attachments.sql` & Backend Chat Attachment Engine** ([ai_chat/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/model.rs), [ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs)):
  - Added `ai_chat_attachments` table linking uploaded `documents` cleanly to chat messages and sessions with tenant/organization isolation.
  - Wired `DocumentsService::upload_document` (`auto_process: true`) directly into `AiChatService::send_message`, feeding OCR text, extracted fields, line items, duplicate alerts, and document tools (`document_get`, `document_create_bill`, `document_ocr_process`, `document_extract_fields`, `expense_claim_create`) into the AI conversation so users can ask questions about attachments or ask the assistant to push them into Accounts Payable as draft bills.
- **Frontend Attachment Picker, Drag-and-Drop & Status Cards** ([AiChatPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/AiChatPanel.tsx), [utils/file.ts](file:///Users/tekhne/web/accounting/frontend/src/utils/file.ts)):
  - Added composer paperclip upload button, drag-and-drop overlay, `Summarize` / `Push to Bill` quick chips, and sanitized attachment badges (`OCR Ready`, `Duplicate?`, `Pushed to Bill`) on conversation bubbles.
- **Tests**: Added backend integration test `test_ai_chat_attachment_ocr_qa_and_push_to_bill_e2e` in [ai_chat_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/ai_chat_tests.rs) and frontend test in [AiAssistantPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AiAssistantPage.test.tsx).

## [0.27.0] - AI Financial Assistant Voice Mode (2026-12-29)

### Added
- **Backend Voice Narration & Mode Support** ([ai_chat/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/model.rs), [ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs)):
  - Added optional `voice_mode` flag to `SendAiChatRequest` tailoring assistant answers with a concise spoken executive summary, and added Rust-generated `spoken_summary` (`format_spoken_summary`) on `AiChatMessageView` stripping Markdown syntax and pipes for clean audio narration.
- **Frontend Bidirectional Voice Mode** ([useVoiceChat.ts](file:///Users/tekhne/web/accounting/frontend/src/hooks/useVoiceChat.ts), [AiChatPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/AiChatPanel.tsx)):
  - Added toolbar **Voice / Voice On** toggle pill, dock **Microphone** dictation button with live interim transcript banner and auto-send in Voice Mode, multi-language locale mapping (`en-US`, `ar-SA`, `es-ES`, `fr-FR`, `hi-IN`), and per-message **Listen / Stop** speech playback controls.

## [0.26.3] - Complex Invoice OCR Extraction: EU Decimals, Split Tax, Multi-Date & Recovery (2026-12-29)

### Added & Improved
- **Complex Layout & Multilingual Extractor Upgrade** ([documents/extractor.rs](file:///Users/tekhne/web/accounting/backend/src/modules/documents/extractor.rs)):
  - Added European comma-decimal normalization (`1.250,00` / `304,00`), Indian lakhs dot/comma tolerance (`1.24.500.00`), receipt quantity operators (`2 × 19.99`, `3 @ 14.50`), and deterministic `(UnitPrice, LineTotal)` quantity recovery when Vision drops small single-digit counts in dense tables.
  - Added month-name dates (`Dec 14, 2026`, `16 Dec 2026`, `18-Dec-2026`), dot-separated dates (`2026.12.05`, `13.12.2026`), explicit invoice-date precedence over PO/service dates, additive split-tax summation (`CGST` + `SGST`), order-level discount line adjustment, German labels (`Rechnungsnummer`, `Rechnungsdatum`, `Zahlungsziel`, `Nettobetrag`, `MwSt`, `Gesamtbetrag`), and keyword-safe itemized row parsing (`Total ...`, `Invoice ...`).

## [0.26.2] - Multi-Format OCR & Two-Column Invoice Extraction Hardening (2026-12-29)

### Fixed
- **Scanned Image-Only PDF Detection & Row Grouping** ([documents/ocr.rs](file:///Users/tekhne/web/accounting/backend/src/modules/documents/ocr.rs), [apple_ocr.swift](file:///Users/tekhne/web/accounting/scripts/apple_ocr.swift)):
  - Restricted `extract_pdf_text_pure` to PDF content streams containing `BT` + `Tj`/`TJ` text operators and rejected `\u{FFFD}` sequences so binary JPEG/PNG streams inside scanned PDFs fall back cleanly to Apple Vision / PDFKit OCR (`accounting_apple_ocr_v2`).
  - Clustered horizontal `VNRecognizedTextObservation` elements onto shared visual rows (`midY` threshold `0.015`, left-to-right) so tabular line items stay intact.
- **Line-Item, Multi-Column Header, Spaced-Comma & Tax-Rate Extraction** ([documents/extractor.rs](file:///Users/tekhne/web/accounting/backend/src/modules/documents/extractor.rs), [documents/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/documents/service.rs)):
  - Checked itemized rows (and two-line split description + numeric triplets) before tax/total summary matching so lines containing `"GST"`/`"Tax"` in descriptions are not dropped.
  - Added two-column metadata trimming in `after_any_prefix`, spaced-comma/multi-dot OCR number normalization (`$1, 120.00`, `2.200.00`), and 4-decimal derived tax-rate precision (`round_dp(4)`).

## [0.26.1] - AI Chat Multi-Domain Tool Selection Accuracy Fix (2026-12-29)

### Fixed
- **Word-Boundary Tool Ranking & Capacity Expansion** ([ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs)):
  - Raised `MAX_TOOLS_IN_REQUEST` from `32` to `64` and replaced substring matching with word-boundary / prefix-aware scoring prioritizing core finance tools and read tools (`keyword_match_count`, `select_tools_for_user`), resolving a multi-domain cutoff where `fixed_asset_list` could be pushed out of the tool window on combined tax/payroll/asset queries.
  - Added unit test `select_tools_includes_all_domains_on_multi_topic_prompt` and verified 10/10 live cross-module accuracy against `DEMO-CO`.

## [0.26.0] - Backend Business Logic Consolidation & Zero Internal Exposure (2026-12-29)

### Changed & Hardened
- **Strict Backend Encapsulation for AI Financial Assistant** ([ai_chat/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/model.rs), [ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs), [AiChatPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/AiChatPanel.tsx), [AiAssistantPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AiAssistantPage.tsx)):
  - Removed internal MCP tool identifiers, raw JSON arguments, database result previews, token counts, upstream provider names, and API key configuration inputs from HTTP responses and browser UI components.
  - Served model catalog, starter prompts, and sanitized `actions_summary` / `mutations_performed` flags directly from the Rust backend while persisting detailed traces strictly inside PostgreSQL and server audit logs.
- **Backend Decimal Summary Endpoints for Taxation, Payroll & Fixed Assets** ([taxation/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/taxation/service.rs), [payroll/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/payroll/service.rs), [fixed_assets/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/fixed_assets/service.rs)):
  - Added `GET /api/v1/organizations/{org_id}/tax/summary`, `/payroll/summary`, and `/fixed-assets/summary` using exact `rust_decimal::Decimal` PostgreSQL aggregations.
  - Removed client-side floating-point `.reduce((s, x) => s + Number(...), 0)` KPI math from [TaxationPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/TaxationPage.tsx), [PayrollPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/PayrollPage.tsx), and [AssetsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AssetsPage.tsx).

## [0.25.1] - Remove API Key Hints from Frontend Responses (2026-12-29)

### Security
- **Strict Backend-Only Key Isolation** ([ai_chat/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/model.rs), [ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs), [AiChatPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/AiChatPanel.tsx)):
  - Removed `key_hint` (`mask_key`) completely from `AiChatConfigView` and frontend UI components so zero prefix, suffix, or fragment of any secret API key is ever transmitted to or rendered in the browser. Only boolean `has_api_key` and backend-managed `key_source` (`environment` / `organization` / `none`) are exposed.
  - Added negative assertions in [ai_chat_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/ai_chat_tests.rs) verifying zero key hints or `sk-or-` substrings appear in API responses.

## [0.25.0] - OpenRouter Gemini-Style Financial AI Chat & Live Task Execution (2026-12-28)

### Added
- **Migration `0028_ai_chat.sql` & Rust `ai_chat` Engine** ([ai_chat/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/model.rs), [ai_chat/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/ai_chat/service.rs), [api/ai_chat.rs](file:///Users/tekhne/web/accounting/backend/src/api/ai_chat.rs)):
  - Added PostgreSQL tables `ai_provider_configs`, `ai_chat_sessions`, and `ai_chat_messages`, plus RBAC permissions `ai:chat` and `ai:manage`.
  - Implemented OpenRouter `/api/v1/chat/completions` integration supporting `openai/gpt-4o`, `google/gemini-2.5-pro`, `google/gemini-2.5-flash`, `anthropic/claude-sonnet-4`, and `openai/gpt-4o-mini` with server `.env` (`OPENROUTER_API_KEY`) fallback and encrypted per-organization API key override via `common::crypto`.
  - Wired multi-round OpenAI/OpenRouter tool calling directly into the platform's RBAC-scoped MCP tool registry (`mcp::tools::call_tool`), supporting both Read-Only financial Q&A and full task execution with audit logging (`ai_chat.completed`) and exposed MCP tools (`ai_chat_config_get`, `ai_chat_sessions_list`, `ai_chat_ask`).
- **Gemini-Style Web Chat UI (`AiChatPanel`, `/assistant` & Slide-Over Drawer)** ([AiChatPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/AiChatPanel.tsx), [AiAssistantPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AiAssistantPage.tsx), [AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx)):
  - Built persistent conversation history, clickable financial & task starter prompts, model selector, **Ask & Act** vs **Read-Only** mode toggle, collapsible tool execution trace cards, Markdown table/list rendering, and OpenRouter configuration dialog.
  - Added global **Ask AI** button (`Cmd/Ctrl+J`) in the header to summon the chat drawer from any screen, alongside the full `/assistant` workspace.
- **Tests & Docs**: Added [ai_chat_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/ai_chat_tests.rs), [AiAssistantPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AiAssistantPage.test.tsx), and documented `ai_chat` in [modules-reference.md](file:///Users/tekhne/web/accounting/docs/modules/modules-reference.md).

## [0.24.2] - Transparent Token Refresh, File Download Auth & Dashboard KPI Polish (2026-12-28)

### Fixed & Improved
- **Transparent JWT Refresh & Stale Session Cleanup** ([api.ts](file:///Users/tekhne/web/accounting/frontend/src/services/api.ts), [useAuth.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useAuth.tsx)):
  - Added deduplicated single-flight refresh token rotation (`tryRefreshAccessToken`) via `fetchWithAuth` whenever a stored `access_token` expires (`401`), retrying the request seamlessly once without flooding `error_logs` with `ExpiredSignature` warnings.
  - Added `AUTH_CLEARED_EVENT` synchronization so invalid/expired refresh tokens cleanly reset React auth state and `localStorage`, and extracted a shared `downloadFile` helper so binary exports (`downloadAuditPack`, `downloadInvoicePdf`, `exportReport`) also benefit from automatic token refresh.
  - Added automated silent refresh retry coverage in [api.test.ts](file:///Users/tekhne/web/accounting/frontend/src/services/api.test.ts).
- **Dashboard KPI Decimal & Line-Wrap Polish** ([DashboardPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/DashboardPage.tsx), [Card.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/Card.tsx)): Formatted GL summary figures consistently to 2 decimals (`formatAmount2`) with single-line `whitespace-nowrap` KPI typography so currency codes do not wrap awkwardly onto a second line.

## [0.24.1] - Official Accounting Platform Logos on `/integrations` (2026-12-28)

### Added & Changed
- **Official Brand Logos for All 16 Supported Accounting Platforms** ([IntegrationLogo.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/IntegrationLogo.tsx), [IntegrationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.tsx)):
  - Added bundled official SVG/PNG brand assets in `frontend/public/logos/` for all 16 supported accounting/ERP providers (`quickbooks_online`, `xero`, `datev`, `zoho_books`, `sage`, `exact_online`, `freshbooks`, `wave`, `dynamics_365`, `odoo`, `sap_business_one`, `afas`, `netsuite`, `myob`, `freeagent`, `tally_prime`).
  - Created `IntegrationLogo` component with crisp light/dark-mode contrast framing and accessible monogram fallback, and wired it across the Supported Platforms directory cards, Connect Form header, Connected Company Connections table, and Selected Connection details panel.
  - Added automated logo rendering assertions in [IntegrationsPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.test.tsx).

## [0.24.0] - Custom SaaS DatePicker Calendar Across All Date Inputs (2026-12-28)

### Added & Changed
- **Custom Interactive Calendar (`DatePicker`)** ([DatePicker.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/DatePicker.tsx), [FormField.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/FormField.tsx), [index.ts](file:///Users/tekhne/web/accounting/frontend/src/components/ui/index.ts)):
  - Built a modern custom `DatePicker` calendar popover rendered via React portal (`createPortal`) with viewport edge/flip positioning, quick Month & Year selectors, weekday grid, highlighted today & selected states, `min`/`max` bounds enforcement, quick **Today** / **Clear** actions, formatted `MMM DD, YYYY` trigger display, full Light & Dark mode harmony, and backing `<input type="date">` synchronization for both controlled React inputs and `react-hook-form`.
  - Automatically upgraded every `<Input type="date" />` field across all modules (Journals, Invoices, Bills, Vouchers, Banking, Reports, Taxation, Payroll, Assets, Inventory, Documents/OCR, Currencies, Integrations, Compliance) to use `DatePicker`.
  - Added automated calendar popover interaction tests in [ui.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/ui.test.tsx).

## [0.23.0] - Flexible Base / Functional Currency Updates Across API, MCP & UI (2026-12-28)

### Added
- **Update Company Base Currency (`functional_currency`)**:
  - Extended `UpdateOrganizationRequest` ([organizations/model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/organizations/model.rs)), `OrganizationService::update` / `update_settings` ([organizations/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/organizations/service.rs)), and MCP `organization_update` ([mcp/tools/mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/mod.rs)) to allow changing an active company's base `functional_currency` to any active ISO 4217 currency (`currencies` table validated), automatically keeping default `reporting_currency` & `organization_currencies` in sync and recording before/after values in immutable `audit_logs`.
  - Added convenient **Base Currency** controls directly in both **Currencies & FX** ([CurrenciesPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/CurrenciesPage.tsx)) and **Organization Entity Profile** ([OrganizationDetailPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationDetailPage.tsx)).
  - Added backend and frontend test coverage in [auth_tenant_org_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/auth_tenant_org_tests.rs), [CurrenciesPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/CurrenciesPage.test.tsx), and [OrganizationDetailPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationDetailPage.test.tsx), and updated [phase1-modules.md](file:///Users/tekhne/web/accounting/docs/modules/phase1-modules.md).

## [0.22.2] - Navigation Smoothness, Scroll Reset, Auth Redirect & Layout Alignment (2026-12-28)

### Fixed
- **Auth Redirect Race Condition** ([useAuth.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useAuth.tsx), [AuthPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AuthPage.tsx)): Held synchronous `fallbackMe` state on `onAuthSuccess` so `ProtectedRoute` never bounces back to `/auth` when signing in via **Explore Shared Demo Company**, logging in, registering, or switching workspaces, and guarded duplicate login clicks.
- **Route Scroll Reset & Query Caching** ([App.tsx](file:///Users/tekhne/web/accounting/frontend/src/App.tsx)): Added `ScrollToTop` on `pathname` changes so desktop and mobile route switches always land cleanly at the top, and configured `QueryClient` defaults (`staleTime: 30_000`, `gcTime: 5 * 60_000`, `refetchOnWindowFocus: false`) to eliminate redundant refetches when navigating back and forth across modules and tabs.
- **Top Header Truncation, Mobile Quick Jump & Table Overflow** ([AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx), [DataTable.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/DataTable.tsx), [IntegrationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.tsx), [InvoicesPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/InvoicesPage.tsx), [BillsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/BillsPage.tsx), [ReportsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ReportsPage.tsx)): Fixed `"Demo Sandbox"` header clipping and expanded Active Organization selector width, added mobile Quick Jump button (`aria-label="Quick jump"`) and bottom sidebar nav clearance (`pb-8`), wrapped DATEV `oauth2_pkce` connector card headers cleanly, tightened responsive table cell padding, moved invoice/bill 2/3 split to `2xl:grid-cols-3`, and wrapped remaining Cash Flow & ledger drill-down tables in `overflow-x-auto`.

## [0.22.1] - Migration Completeness Audit & Fresh Database Parity Verification (2026-12-28)

### Audited & Updated
- **Complete Schema Parity Check (`0001`–`0027`)**: Verified zero DDL statements exist outside `migrations/`, confirmed byte-for-byte `_sqlx_migrations` checksum parity and zero `pg_dump --schema-only` differences between `accounting_dev` and a freshly created PostgreSQL database migrated solely from `migrations/`, and updated [docs/database/schema.md](file:///Users/tekhne/web/accounting/docs/database/schema.md) to document all 27 migration files (`0001` through `0027`) and fresh database provisioning.

## [0.22.0] - Shared Demo Company Assigned to All Users & Full-Platform Exploration Seed (2026-12-28)

### Added
- **Migration `0027_shared_demo_company.sql` & Full-Module `demo` Service** ([demo/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/demo/service.rs)):
  - Provisioned a shared `Demo Sandbox` tenant (`slug = 'demo-sandbox'`) and canonical **Global Commerce Demo Company** (`code = 'DEMO-CO'`, US GAAP / USD) automatically seeded idempotently per module on backend startup ([main.rs](file:///Users/tekhne/web/accounting/backend/src/main.rs)) and via CLI ([seed_demo.rs](file:///Users/tekhne/web/accounting/backend/src/bin/seed_demo.rs)), backfilling any module that is empty ("seed it if it's not there").
  - Populated complete exploration data across every module inside `DEMO-CO`: `us_gaap_standard` COA, 12 monthly periods, US tax codes & `tax_returns`, multi-currency FX rates (`EUR`/`GBP`/`INR`/`AED`/`JPY`) & `currency_revaluations`, posted/reversed/draft double-entry journals, customers & paid/draft invoices, suppliers & paid/unpaid bills, quotes, purchase orders, credit notes, debit notes & receipt/payment vouchers, operating checking bank account with imported transactions, reconciliation & bank rule, recurring invoice/bill templates & recurring journal, inventory items/movements/adjustments & price list, employee & paid payroll run, fixed asset + depreciation, operating budget, OCR invoice document extraction, reporting tag (`Department`), expense claim, project + billable time entry, confirmed sales order, delivery challan, collected retainer invoice, customer portal token, workflow rule, scheduled report, audit workpaper, and Xero sandbox connector.
  - Added easy-to-replicate seeding tooling: [scripts/seed_demo.sh](file:///Users/tekhne/web/accounting/scripts/seed_demo.sh), [scripts/demo_seed_manifest.json](file:///Users/tekhne/web/accounting/scripts/demo_seed_manifest.json), [docs/deployment/demo-seeding.md](file:///Users/tekhne/web/accounting/docs/deployment/demo-seeding.md), and `make seed`.
  - Assigned **all existing active users** (`assign_all_users`) and **every newly registered/invited user** ([auth/service.rs](file:///Users/tekhne/web/accounting/backend/src/auth/service.rs), [tenants/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/tenants/service.rs)) to `demo-sandbox`, plus added `demo@ledgerai.io` (`DemoPass123!`) for 1-click sign-in while keeping `resolve_user_tenant` defaulting existing users to their primary workspace.
- **Frontend Workspace Switcher & 1-Click Demo Exploration** ([api.ts](file:///Users/tekhne/web/accounting/frontend/src/services/api.ts), [useAuth.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useAuth.tsx), [AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx), [DashboardPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/DashboardPage.tsx), [AuthPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AuthPage.tsx)):
  - Added `switchTenant` (`POST /api/v1/auth/refresh`), top-bar Workspace switcher + **Explore Demo** button, **Open Shared Demo Company** empty-state CTA on the Dashboard, and **Explore Shared Demo Company** 1-click sign-in on `/auth`.
- **Tests & Docs**: Added `test_shared_demo_company_assigned_to_all_users_and_seeded` ([auth_tenant_org_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/auth_tenant_org_tests.rs)), 1-click demo login unit test in [AuthPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AuthPage.test.tsx), and updated [phase1-modules.md](file:///Users/tekhne/web/accounting/docs/modules/phase1-modules.md) and [modules-reference.md](file:///Users/tekhne/web/accounting/docs/modules/modules-reference.md).

## [0.21.0] - Unlimited Multi-Company Scaling & Automatic Full Feature Provisioning (2026-12-28)

### Added & Improved
- **Zero Company Count Limits & Full Out-of-the-Box Provisioning** ([organizations/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/organizations/service.rs), [mcp/tools/mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/mod.rs)):
  - Updated `OrganizationService::create` so every newly created company (via Web UI, REST API, or MCP `organization_create`) automatically provisions its framework-aligned starter Chart of Accounts (`us_gaap_standard` for `us_gaap`, `ifrs_standard` otherwise, unless explicitly opted out with `"none"`), 12 monthly fiscal periods for the current year, reporting currency setup, and country-specific GST/VAT/Sales Tax codes & rates (`TaxationService::bootstrap_country_taxes_tx` now runs unconditionally on every new company), with every platform feature enabled and completely isolated per company.
  - Made [ChartOfAccountsService::apply_template_tx](file:///Users/tekhne/web/accounting/backend/src/modules/chart_of_accounts/service.rs) and [AccountingPeriodService::generate_fiscal_year_tx](file:///Users/tekhne/web/accounting/backend/src/modules/accounting_periods/service.rs) idempotently return existing + newly created rows when re-invoked.
- **Unbounded Frontend Company Switching & Pagination**:
  - Added `api.listAllOrganizations` ([api.ts](file:///Users/tekhne/web/accounting/frontend/src/services/api.ts)) and updated [useActiveOrg.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useActiveOrg.tsx), [DashboardPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/DashboardPage.tsx), and [McpPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/McpPage.tsx) to automatically iterate all organization pages beyond 100+ companies, and fixed `activateNewOrganization` cache totals.
  - Added paginated server browsing controls and dynamic fiscal year defaults in [OrganizationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationsPage.tsx) plus fast company search/switching inside the `⌘K` Quick Jump palette ([AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx)).
- **Automated Tests & Documentation**:
  - Added `test_unlimited_companies_and_all_features_provisioned_on_every_company` in [auth_tenant_org_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/auth_tenant_org_tests.rs), expanded [OrganizationsPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationsPage.test.tsx) for multi-page `>100` company scaling, and updated [phase1-modules.md](file:///Users/tekhne/web/accounting/docs/modules/phase1-modules.md) and [modules-reference.md](file:///Users/tekhne/web/accounting/docs/modules/modules-reference.md).

## [0.20.0] - 16 External Accounting & ERP Connectors + 1-Click Full Books Import (2026-12-28)

### Added
- **Migration `0026_expand_integration_providers.sql` & Expanded Catalog**: Expanded external accounting integrations from 6 to **16 platforms** ([model.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/model.rs), [extended_connectors.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/extended_connectors.rs)): added **FreshBooks**, **Wave Accounting (GraphQL)**, **Microsoft Dynamics 365 Business Central (OData v2.0)**, **Odoo**, **SAP Business One Service Layer**, dedicated **AFAS Profit** (`AfasToken` auth), **Oracle NetSuite SuiteTalk**, **MYOB Business**, **FreeAgent**, and **TallyPrime** (XML/JSON gateway parser & voucher importer), alongside QuickBooks Online, Xero, DATEV, Zoho Books, Sage, and Exact Online.
- **End-to-End Books Import Engine** ([service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/integrations/service.rs)): Upgraded `IntegrationService::run_sync` to default to all 6 accounting entity types (`accounts`, `customers`, `suppliers`, `invoices`, `bills`, `journals`) processed in strict dependency order, automatically linking matching local COA codes, auto-resolving/creating missing customers and suppliers during invoice/bill import, and recording idempotent `integration_mappings`.
- **1-Click Import UI & Directory Search** ([IntegrationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.tsx)): Added searchable 16-app directory cards, dynamic provider selector, per-entity sync checkboxes, and **Import All Books Data** 1-click button; updated [external-accounting.md](file:///Users/tekhne/web/accounting/docs/integrations/external-accounting.md), [integrations_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/integrations_tests.rs), and [IntegrationsPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.test.tsx).

## [0.19.0] - Complete MCP Tool Parity & External Application Authentication (2026-12-28)

### Added
- **Full Platform MCP Tool Parity** (`backend/src/mcp/tools/`):
  - **Identity, Tenant, RBAC & Token Management**: Added `auth_me`, `user_preferences_update`, `tenant_member_list`, `tenant_member_add`, `rbac_role_list`, `rbac_permission_list`, `mcp_token_list`, `mcp_token_create`, and `mcp_token_revoke` in [mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/mod.rs).
  - **Accounting, Ledger, Currencies & Commercial**: Added `ledger_summary`, `currency_exchange_rate_list`, `currency_revaluation_list` in [accounting.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/accounting.rs), plus `quote_get`, `purchase_order_get`, `purchase_order_cancel`, `credit_note_get`, and `credit_note_void` in [commercial.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/commercial.rs).
  - **Banking, Recurring, Assets, Budgets, Documents, Taxation, Audit & Integrations**: Added `bank_rule_delete` ([banking.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/banking.rs)), `recurring_template_delete` ([recurring.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/recurring.rs)), `fixed_asset_get` and `budget_get` ([assets_budgets.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/assets_budgets.rs)), `document_download` ([documents.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/documents.rs)), `tax_code_get` and `tax_return_get` ([taxation.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/taxation.rs)), `audit_pack_export` ([mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/mod.rs)), and `integration_oauth_authorize_url` / `integration_oauth_callback` ([integrations.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/integrations.rs)).
  - **Operations, Controls, Orders & India Compliance** ([zoho_suite.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/zoho_suite.rs)): Added `reporting_tag_value_add`, `journal_tag_get`, `csv_import_preview`, `price_list_list`, `price_list_item_resolve`, `inventory_adjustment_list`, `expense_claim_list`, `expense_claim_reimburse`, `project_list`, `time_entry_list`, `project_profitability_get`, `sales_order_list`, `sales_order_confirm`, `delivery_challan_list`, `delivery_challan_dispatch`, `delivery_challan_convert`, `retainer_list`, `workflow_rule_list`, `scheduled_report_list`, `scheduled_report_run_due`, `portal_token_list`, `portal_token_revoke`, `india_tds_section_list`, `india_tds_list`, `india_tds_challan_deposit`, `india_gstr2b_list`, and `india_einvoice_list`.
  - **MCP Resources**: Added `accounting://session/permissions` and `accounting://tax/regimes` in [resources/mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/resources/mod.rs).
- **External App Authentication, Scoped Discovery & Gateway Enforcement**:
  - Updated [server.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/server.rs) to accept `Authorization: Bearer <token>`, `X-MCP-Token: <token>`, and `X-API-Key: <token>` headers, and dynamically filter `tools/list` results to permitted tools when authenticated.
  - Wired centralized `required_permission_for_tool` + `organization_id` RBAC/scope/allowlist enforcement in `call_tool` ([mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/mod.rs), [permissions/mod.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/permissions/mod.rs)).
  - Enhanced [McpPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/McpPage.tsx) to dynamically load all RBAC scopes, support per-organization restrictions (`allowed_organization_ids`), token expiration (`expires_in_days`), and display `X-MCP-Token` / `X-API-Key` header support; updated [mcp-overview.md](file:///Users/tekhne/web/accounting/docs/mcp/mcp-overview.md).
  - Extended [mcp_protocol_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/mcp_protocol_tests.rs) and [McpPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/McpPage.test.tsx).

## [0.18.0] - Complete End-to-End Test Coverage & Tenant Cache Isolation (2026-12-28)

### Added
- **Backend E2E Integration Suite** ([e2e_completeness_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/e2e_completeness_tests.rs)): End-to-end PostgreSQL + HTTP + MCP + RBAC tests covering Recurring Journals (`recurring_journals` execution & schedule advancement), Bulk Account Reclassification (`/accounts/bulk-recategorize` + `read_only` RBAC denial), Sales Orders (confirm -> invoice conversion), Delivery Challans (dispatch stock deduction -> invoice conversion), Customer Self-Service Portal (comment, online invoice payment -> `paid` GL settlement, token revocation), Vendor Self-Service Portal (bill upload to OCR inbox), India TDS Sec 194J deduction -> ITNS-281 challan deposit, Scheduled Reports execution, Trial Balance verification, and cross-tenant isolation.
- **Frontend Page Tests**: Added [DashboardPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/DashboardPage.test.tsx), [PeriodsPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/PeriodsPage.test.tsx), [TeamPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/TeamPage.test.tsx), and expanded [ZohoPages.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ZohoPages.test.tsx) across all tabs and interactive actions.

### Fixed
- **Tenant Switch / New Workspace Cache Isolation** ([useAuth.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useAuth.tsx), [useActiveOrg.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useActiveOrg.tsx)): Scoped the active organizations React Query cache key by `me?.tenant.id` and cleared stale `accounting_active_org_id` + non-auth queries on `onAuthSuccess` and `logout`, eliminating stale-org 404 requests when switching or onboarding new tenants.

## [0.17.0] - Unified Design System & Platform-Wide UI/UX Alignment (2026-12-28)

### Changed
- **Centralized Design System Primitives** (`frontend/src/index.css`, `frontend/src/components/ui/`):
  - Expanded token variables (`--bg-hover`, `--brand-glow`, custom scrollbars, `.bg-workspace-glow`), refined `Button` / `buttonClasses`, extended `FormField` (`FIELD_BASE_NO_WIDTH` width-override resolution, `SearchInput`, `Checkbox`), added `TableContainer`/`Table`/`Thead`/`Tbody`/`Tfoot`/`Tr`/`Th`/`Td` primitives, added `ConfirmDialog`, `NoActiveOrgCard` (`useInRouterContext` safe), `PageSkeleton`, and expanded `statusBadgeVariant`.
  - Updated sticky frosted top bar in [AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx) to prevent scrolled content bleed in Dark Mode and refined mobile company selector truncation.
- **Full Platform Page Migration & Responsive Fixes**:
  - Migrated legacy pages ([JournalsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/JournalsPage.tsx), [InvoicesPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/InvoicesPage.tsx), [BillsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/BillsPage.tsx), [BankingPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/BankingPage.tsx), [OrganizationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationsPage.tsx), [OrganizationDetailPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationDetailPage.tsx), [CurrenciesPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/CurrenciesPage.tsx), [PeriodsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/PeriodsPage.tsx), [TeamPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/TeamPage.tsx), [ErrorLogsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ErrorLogsPage.tsx), [McpPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/McpPage.tsx), [ErrorBoundary.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ErrorBoundary.tsx)) to unified design system components and semantic theme tokens.
  - Aligned remaining table markup in [ReportsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ReportsPage.tsx), [AuditPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/AuditPage.tsx), [TaxationPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/TaxationPage.tsx), [PayrollPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/PayrollPage.tsx), [IntegrationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/IntegrationsPage.tsx), and [SubledgerViews.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/SubledgerViews.tsx).
  - Resolved mobile (`390px`) horizontal overflow on Accounts Receivable/Payable pill tabs and data-table grids (`min-w-0`), standardized AGING KPI decimal formatting, and expanded [ui.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/ui/ui.test.tsx).

## [0.16.0] - Full Zoho Books Left-Sidebar Feature Parity Expansion (2026-12-28)

### Added
- **Milestone A (`0022_create_tags_locks_imports.sql`) — Controls, Dimensions & Onboarding**:
  - Added **Reporting Tags & Cost Centers** (`reporting_tags`, `reporting_tag_values`, `journal_line_tags`) plus dimensional **Tag P&L** filtering (`ProfitAndLossQuery.tag_value_id` & `GET /reports/tag-pnl`).
  - Added **Module-Level Transaction Locks** (`module_locks`: `sales`, `purchases`, `banking`, `accountant`) enforced inside GL posting paths.
  - Added **Recurring Journals** (`recurring_journals`), **Bulk Account Reclassification** (`/accounts/bulk-recategorize`), and **CSV Onboarding Importer** (`/import/preview` & `/import/execute` for Customers, Suppliers, Items, COA, Opening Balances).
- **Milestone B (`0023_create_inventory_adj_pricelists_expenses.sql`) — Operations & Expenses**:
  - Added **Inventory Adjustments** (`inventory_adjustments`) with GL shrinkage/gain postings and perpetual valuation sync.
  - Added **Price Lists** (`price_lists`, `price_list_items`) supporting percentage tiers and SKU overrides.
  - Added **Employee Expense Claims & Billable Expenses** (`expense_claims`) with approval -> payable/reimbursement journals and 1-click Invoice conversion.
- **Milestone C (`0024_create_projects_orders_retainers.sql`) — Projects, Orders & Deposits**:
  - Added **Projects & Time Tracking** (`projects`, `time_entries`), live profitability tracking, and 1-click unbilled-hours-to-invoice conversion.
  - Added **Sales Orders** (`sales_orders`), **Delivery Challans** (`delivery_challans` with dispatch stock issue & invoice conversion), and **Retainer Invoices** (`retainer_invoices`, collecting `DR Cash / CR Customer Deposits 2300` and offsetting final invoices).
- **Milestone D (`0025_create_workflows_portals_india_compliance.sql`) — Automation, Portals & India Pack**:
  - Added **Workflow Rules** (`bill_over_threshold`, `invoice_overdue_reminder`, `scheduled_digest`), **Scheduled Reports**, and **Customer & Vendor Self-Service Portals** (`portal_tokens`, online invoice payment link, quote acceptance, vendor OCR bill upload).
  - Added **India Compliance Pack**: Section-wise **TDS Deductions** (`194C/194J/194H/194I`), **GSTR-2B ITC Reconciliation**, and NIC IRP **e-Invoice (IRN/QR)** & **e-Way Bill** payload generation.
- **UI & Tests**: Added [OperationsHubPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OperationsHubPage.tsx), [ControlsCompliancePage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ControlsCompliancePage.tsx), 31 new MCP tools in [zoho_suite.rs](file:///Users/tekhne/web/accounting/backend/src/mcp/tools/zoho_suite.rs), [zoho_features_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/zoho_features_tests.rs), and [ZohoPages.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/ZohoPages.test.tsx).

## [0.15.0] - Unified Vouchers Center, Debit Notes & Standalone Payment/Receipt Vouchers (2026-12-27)

### Added
- **Migration `0021_create_debit_notes_and_vouchers.sql`**:
  - Added `debit_notes`, `debit_note_lines`, `debit_note_applications` supporting both Purchase Debit Notes (`vendor_debit`) and Supplementary Sales Debit Notes (`sales_debit`), plus RBAC permissions (`debit_note:read`, `debit_note:manage`, `debit_note:approve`).
  - Extended `payments` with `customer_id`, `supplier_id`, and `offset_account_id` (`payment:read`, `payment:create`) so standalone Receipt (`RCP-YYYY-NNNNN`) and Payment (`PAY-YYYY-NNNNN`) vouchers work for open bills/invoices, customer/supplier advances, and direct Cash/Bank GL entries.
- **Rust Backend Services (`commercial` & `vouchers`)**:
  - Implemented `CommercialService` Debit Note workflow (`list_debit_notes`, `get_debit_note`, `create_debit_note`, `approve_debit_note`, `apply_debit_note`, `void_debit_note`) posting balanced double-entry journals (`DR AP / CR Expense + Tax` or `DR AR / CR Revenue + Tax`).
  - Implemented `VouchersService` (`list_payment_vouchers`, `create_payment_voucher`) delegating bill/invoice settlement to AP/AR services while posting direct/advance cash & bank vouchers atomically.
- **REST API & MCP Tools**:
  - Added `/api/v1/organizations/{org_id}/debit-notes*` and `/api/v1/organizations/{org_id}/payments` endpoints documented in OpenAPI.
  - Added 8 MCP tools: `debit_note_list`, `debit_note_get`, `debit_note_create`, `debit_note_approve`, `debit_note_apply`, `debit_note_void`, `payment_voucher_list`, and `payment_voucher_create`.
- **Frontend Unified Vouchers Hub (`/vouchers`) & AP/AR Tabs**:
  - Added [VouchersPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/VouchersPage.tsx) and [VoucherPaymentsPanel.tsx](file:///Users/tekhne/web/accounting/frontend/src/components/VoucherPaymentsPanel.tsx) providing 1-click tabs to create **Quotation**, **Sales**, **Purchase**, **Payment**, **Receipt**, **Credit Note**, **Debit Note**, and **Journal Entry** transactions, plus `Debit Notes` and `Payments`/`Receipts` tabs in AP and AR.
- **Tests**: Added [vouchers_debit_notes_tests.rs](file:///Users/tekhne/web/accounting/backend/tests/vouchers_debit_notes_tests.rs) and [VouchersPage.test.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/VouchersPage.test.tsx).

## [0.14.0] - OCR Document Reader & Automated Bill Capture (2026-12-27)

### Added
- **Migration `0020_create_documents_and_ocr.sql`**: Added `documents`, `document_extractions`, `bills.source_document_id`, audit triggers, and RBAC permissions (`document:read`, `document:upload`, `document:process`, `document:manage`).
- **Multi-Engine OCR & File Reader (`modules::documents`)**:
  - Pure-Rust PDF text & compressed stream (`flate2` / `BT..ET`) extractor, UTF-8 `TXT`/`CSV`/`JSON` reader, Apple Vision (`VNRecognizeTextRequest` + `PDFKit` via `scripts/apple_ocr.swift`) on macOS, and `pdftotext`/`tesseract` CLI fallbacks.
  - Deterministic structured invoice/receipt field extractor (`supplier_name`, `supplier_tax_id`, `invoice_number`, `issue_date`, `due_date`, `currency_code`, `subtotal`, `tax_total`, `total_amount`, line items, confidence score, validation warnings, supplier matching, and duplicate bill detection).
- **Safe AP Draft Bill Push (`DocumentsService::create_bill_from_document`)**: Validates extracted fields, stores object-storage provenance under `OBJECT_STORAGE_DIR` (`storage/documents`), and creates an editable **Draft Bill** (`status = 'draft'`) through `AccountsPayableService::create_bill` without ever auto-posting unapproved entries.
- **REST API & MCP Tools**: Added `/api/v1/organizations/{org_id}/documents` endpoints (multipart upload, base64 upload, OCR process, field correction, draft bill push) and 6 MCP tools (`document_list`, `document_get`, `document_upload`, `document_ocr_process`, `document_extract_fields`, `document_create_bill`).
- **Web UI (`DocumentsPage.tsx`)**: Added **Documents & OCR** page (`/documents`) with file upload, live OCR scan, editable extracted invoice fields & line items, validation alerts, and Draft Bill creation shortcut.
- **Tests**: Added `backend/tests/documents_ocr_tests.rs` (PDF OCR -> Draft Bill -> Approve -> Trial Balance, duplicate detection + MCP extraction/bill creation, Apple Vision PNG OCR, tenant isolation) and `frontend/src/pages/DocumentsPage.test.tsx`.

## [0.13.0] - Fixed Assets Register, Budgets vs Actual & 30/90/180-Day Cash Flow Forecast (2026-12-26)

### Added
- Created PostgreSQL migration `migrations/0019_create_fixed_assets_and_budgets.sql` introducing `fixed_assets`, `asset_depreciation_entries`, `budgets`, `budget_lines`, and RBAC permissions (`asset:read/manage`, `budget:read/manage`).
- Implemented `FixedAssetsService` (`backend/src/modules/fixed_assets/`) with straight-line & declining-balance depreciation schedules, automated `DR Depreciation Expense / CR Accumulated Depreciation 1590` posting batches, and double-entry asset disposal (`dispose_asset`) recognizing Gain/Loss cleanly.
- Implemented `BudgetsService` (`backend/src/modules/budgets/`) supporting multi-account monthly fiscal budgets and Budget-vs-Actual YTD variance reporting (`budget_vs_actual`, `compute_budget_variance`), plus `ReportingService::cash_flow_forecast` projecting 30/90/180-day cash runway from liquid cash, open AR/AP due dates, and active recurring schedules.
- Exposed REST/OpenAPI endpoints (`/fixed-assets/*`, `/budgets/*`, `/reports/cash-flow-forecast`) and 8 MCP tools (`fixed_asset_*`, `budget_*`, `report_budget_vs_actual`, `report_cash_flow_forecast`).
- Built `AssetsPage` (`/assets`) with i18n nav entries (`en`, `ar`, `es`, `fr`, `hi`), added **Budget vs Actual** and **Cash Forecast (30/90/180d)** tabs to `ReportsPage.tsx`, added demo seed data (`seed_demo.rs`), and created `assets_budgets_forecast_tests.rs`.

## [0.12.0] - Automated Bank Rules Engine & Recurring Invoices/Bills (2026-12-26)

### Added
- Created PostgreSQL migration `migrations/0018_create_bank_rules_and_recurring.sql` adding `bank_rules`, `recurring_templates`, and RBAC permissions (`bank_rule:read/manage`, `recurring:read/manage`).
- Added automated bank categorization engine (`BankingService::list_bank_rules`, `create_bank_rule`, `delete_bank_rule`, `apply_bank_rules`, and `rule_matches_transaction`) supporting inflow/outflow filtering, operator matching (`contains`, `equals`, `starts_with`), optional tax splits, atomic balanced GL journal posting, and automatic linking to in-progress bank reconciliations.
- Built `RecurringService` (`backend/src/modules/recurring/`) managing weekly/biweekly/monthly/quarterly/yearly recurring invoices & bills (`create_template`, `toggle_template`, `delete_template`, `run_due_templates`) with deterministic month-end date advancement (`advance_schedule_date`) and optional auto-approval.
- Exposed REST/OpenAPI endpoints (`/bank-rules`, `/bank-accounts/{bank_account_id}/apply-rules`, `/recurring-templates`, `/recurring-templates/run-due`) and 7 MCP tools (`bank_rule_*`, `recurring_*`) with full RBAC mapping.
- Integrated `BankRulesPanel` into `BankingPage.tsx`, `RecurringTemplatesPanel` into `AccountsReceivablePage.tsx` and `AccountsPayablePage.tsx`, seeded demo bank rules & recurring schedules, and added integration tests (`automation_rules_tests.rs`).

## [0.11.0] - Inventory-Linked Invoices/Bills, Line Tax Code UI & Branded Invoice PDF (2026-12-26)

### Added
- Created PostgreSQL migration `migrations/0017_invoice_bill_inventory_links.sql` adding `inventory_item_id` links to `invoice_lines` and `bill_lines`.
- Refactored `InventoryService::record_movement_internal_tx` to share atomic stock updates cleanly across `approve_invoice` (auto `sale_issue` + `DR COGS / CR 1200 Inventory`) and `approve_bill` (auto `purchase_receipt` updating weighted-average valuation without double-counting AP).
- Added Branded Tax Invoice PDF export (`AccountsReceivableService::export_invoice_pdf`, `GET /api/v1/organizations/{org_id}/invoices/{invoice_id}/pdf`, and `invoice_pdf_export` MCP tool).
- Wired Inventory SKU auto-fill dropdowns, Country Tax Code selectors (`tax_code_id`), and 1-click **Download PDF** into `InvoicesPage.tsx` and `BillsPage.tsx`.

## [0.10.0] - Sales Quotes, Purchase Orders & Sales/Vendor Credit Notes (2026-12-26)

### Added
- Created PostgreSQL migration `migrations/0016_create_quotes_pos_credits.sql` introducing `quotes`, `quote_lines`, `purchase_orders`, `purchase_order_lines`, `credit_notes`, `credit_note_lines`, `credit_note_applications`, optional links (`invoices.quote_id`, `bills.purchase_order_id`), and RBAC permissions (`quote:*`, `purchase_order:*`, `credit_note:*`).
- Implemented `CommercialService` (`backend/src/modules/commercial/`) with full double-entry GL postings (`sales_credit`: `DR Revenue + Output Tax / CR AR 1100`; `vendor_credit`: `DR AP 2010 / CR Expense + Input Tax`), atomic credit allocations against open invoices/bills, 1-click Quote-to-Invoice conversion, and 1-click PO-to-Bill conversion.
- Exposed 18 REST/OpenAPI endpoints (`/quotes/*`, `/purchase-orders/*`, `/credit-notes/*`) and 12 MCP tools (`quote_*`, `purchase_order_*`, `credit_note_*`) guarded by RBAC mappings.
- Added `QuotesPanel`, `PurchaseOrdersPanel`, and `CreditNotesPanel` (`frontend/src/components/CommercialPanels.tsx`) integrated into `AccountsReceivablePage` and `AccountsPayablePage`, demo commercial data in `seed_demo.rs`, and full Rust + Vitest coverage (`commercial_tests.rs`, `AccountsReceivablePage.test.tsx`, `AccountsPayablePage.test.tsx`).

## [0.9.0] - Accountant Audit Workbench, Anomaly Screening & Provenance (2026-12-26)

### Added
- Created PostgreSQL migration `migrations/0015_create_audit_workbench.sql` introducing `audit_workpapers`, granting `audit:read` to `accountant`, and seeding `audit:review` permission across accountants, auditors, finance managers, and admins.
- Implemented continuous audit engine (`AuditService::run_workbench`, `compute_audit_health_score`) verifying 8 automated control checks (Double-Entry Equilibrium, Balance Sheet `A=L+E`, Segregation of Duties maker vs checker, duplicate vendor bills within 7 days, high-value/round-sum outliers, weekend/backdated period cutoff, bank reconciliation completeness, and statutory tax/MCP oversight).
- Added document-to-GL provenance tracing (`AuditService::trace_provenance`), auditor workpaper sign-off workflows (`upsert_workpaper`), and 1-click PDF/XLSX/CSV/JSON Audit Readiness Pack exports (`export_audit_pack`), exposed via REST (`/audit/workbench|workpapers|provenance|export`) and 4 new MCP tools (`audit_health_check`, `audit_provenance_trace`, `audit_workpaper_list`, `audit_workpaper_upsert`).
- Upgraded `AuditPage` (`/audit`) onto the centralized Design System with Audit Health KPI cards, Control Checklist, Anomaly Review & Workpaper sign-off modals, Provenance Chain Tracer modal, Before/After JSON Diff viewer, and expanded `AuditPage.test.tsx` + `audit_workbench_tests.rs`.

## [0.8.1] - Per-Ledger Activity & Transaction Count Reporting (2026-12-26)

### Added
- Added `ReportingService::ledger_activity` (`GET /api/v1/organizations/{org_id}/reports/ledger-activity`), `report_general_ledger` MCP tool, and `ledger_summary` multi-format export (`PDF`, `XLSX`, `CSV`, `JSON`) tracking per-ledger transaction counts (`COUNT(DISTINCT je.id)`), journal line counts, opening/closing balances, debits, credits, net movement, and last transaction date.
- Added **Per-Ledger Activity** tab to `ReportsPage` (`/reports`) with KPI summary cards, account type & search filters, zero-activity toggle, and one-click transaction drill-down modal, plus unit, integration, and Vitest coverage.

## [0.8.0] - Country-Specific GST / VAT & Tax Compliance Module (2026-12-26)

### Added
- Created immutable PostgreSQL migration `migrations/0014_create_taxation.sql` introducing configurable `taxes`, effective-dated versioned `tax_rates`, `tax_returns`, `invoice_lines.tax_code_id` / `bill_lines.tax_code_id`, and granular `tax:read`, `tax:manage`, and `tax:file` RBAC permissions.
- Implemented country tax compliance templates (`backend/src/modules/taxation/templates.rs`) covering **India (`IN` GST: CGST+SGST / IGST, TDS, GSTR-3B)**, **UK (`GB` HMRC MTD VAT Boxes 1–9)**, **UAE (`AE` FTA VAT 201)**, **EU (`DE`, `FR`, `NL`, `ES`, `IT`, ... Reverse Charge & VAT)**, **Singapore (`SG` IRAS GST F5)**, **Australia (`AU` BAS GST)**, **Canada (`CA` GST/HST)**, and **United States (`US` State & Local Sales/Use Tax)**, plus automatic country provisioning during `OrganizationService::create`.
- Implemented `TaxationService` (`backend/src/modules/taxation/service.rs`) supporting deterministic exclusive/inclusive tax calculation, India intra-state vs inter-state GST split, immutable rate version history, periodic return generation from posted AR/AP documents, statutory filing, and double-entry GL tax settlement/refund postings (`DR 2200 / CR 1010`).
- Integrated optional `tax_code_id` rate resolution directly into `AccountsReceivableService` and `AccountsPayableService`, exposed 11 REST/OpenAPI endpoints (`/tax/regimes`, `/organizations/{org_id}/tax/...`) and 11 MCP tools (`tax_*`) with permission checks.
- Built `/taxation` (`TaxationPage`) UI with Country Regime banner, Tax Returns & Statutory Box inspector, Tax Codes & Immutable Version History manager, and Rust-backed Tax Calculator; updated multi-language nav (`en`, `ar`, `es`, `fr`, `hi`), `McpPage` scopes, demo seed (`seed_demo.rs`), PostgreSQL/MCP integration tests (`taxation_tests.rs`), and Vitest UI coverage (`TaxationPage.test.tsx`).

## [0.7.0] - Perpetual Inventory & Global Payroll Modules (2026-12-26)

### Added
- Created immutable PostgreSQL migration `migrations/0013_create_inventory_and_payroll.sql` adding `inventory_items`, `inventory_movements`, `employees`, `payroll_runs`, `payroll_run_lines`, updated_at triggers, and granular RBAC permissions (`inventory:read/manage/adjust`, `payroll:read/manage/approve/pay`).
- Implemented `InventoryService` (`backend/src/modules/inventory/`) with exact `Decimal` perpetual weighted-average valuation (`compute_weighted_avg_update`), negative-stock prevention (`409 Conflict`), and atomic GL journal postings (`DR 1200` on receipts, `DR 5010 / CR 1200` on issues).
- Implemented `PayrollService` (`backend/src/modules/payroll/`) with exact gross-to-net payslip calculation (`compute_payroll_line`), employee directory, and full run workflow posting balanced accrual (`DR 6010 / CR 2100 + 2200`) & disbursement (`DR 2100 / CR 1010`) journals plus reversal on approved-run cancellation.
- Exposed REST/OpenAPI endpoints (`/inventory/items|valuation|movements`, `/payroll/employees|runs/...`) and registered 14 MCP tools (`inventory_*`, `payroll_*`) with explicit permission mappings.
- Built `/inventory` (`InventoryPage`) and `/payroll` (`PayrollPage`) React views with centralized Design System components, multi-language nav keys (`en`, `ar`, `es`, `fr`, `hi`), `McpPage` permission scopes, idempotent demo seed data (`seed_demo.rs`), Rust/PostgreSQL/MCP integration tests (`inventory_and_payroll_tests.rs`), and Vitest UI suites.

## [0.6.2] - Comprehensive Logic, Module & Function Documentation (2026-12-26)

### Added & Updated
- Created `docs/README.md` index linking every architecture, accounting, API, MCP, integration, security, database, and testing guide.
- Documented all backend services, mathematical formulas, state transitions, and shared functions in `docs/modules/modules-reference.md`, `docs/architecture/common-utilities.md`, `docs/architecture/frontend-architecture.md`, `docs/accounting/accounts-receivable-and-payable.md`, `docs/accounting/banking-and-reconciliation.md`, `docs/accounting/reporting-and-exports.md`, and `docs/integrations/external-accounting.md`.
- Updated `docs/architecture/system-architecture.md`, `docs/accounting/double-entry-engine.md`, `docs/security/security-architecture.md`, and `docs/testing/testing-strategy.md` to reflect all implemented modules through external integrations and UI design system.

## [0.6.1] - Centralized UI Design System, Dark/Light Themes & Visualizations (2026-12-26)

### Added
- Created a centralized design token system (`tailwind.config.js`, `src/index.css`) and `ThemeProvider` (`src/hooks/useTheme.tsx`) supporting Light and Dark themes with `tabular-nums` alignment (`Inter` & `JetBrains Mono`).
- Built the shared component library in `frontend/src/components/ui/` (`Button`, `Badge`, `Card`, `StatCard`, `PageHeader`, `Tabs`, `Field`/`Input`/`Select`/`Textarea`, `Alert`, `Modal`, `EmptyState`, `TableSkeleton`, sortable/paginated `DataTable`, and SVG `FinancialBarChart` / `CompositionBar`).
- Upgraded `AppShell` with responsive mobile/tablet navigation drawer, sticky frosted header, Light/Dark switcher, and a `⌘K` Quick Jump Command Palette.
- Refactored flagship pages (`AuthPage`, `DashboardPage`, `ReportsPage`, `LedgerPage`, `ChartOfAccountsPage`, `AccountsReceivablePage`, `AccountsPayablePage`, `SubledgerViews`, `IntegrationsPage`) onto shared UI primitives and documented the architecture in `docs/architecture/design-system.md`.

## [0.6.0] - External Accounting Integrations & LLM Permission Controls (2026-12-26)

### Added
- Added PostgreSQL migration `0012_create_integrations.sql` creating `integrations` (with deny-by-default `ai_read_enabled` & `ai_write_enabled` gates), `integration_credentials`, `integration_mappings`, `integration_sync_jobs`, `integration_sync_logs`, and RBAC permissions (`integration:read`, `integration:write`, `integration:sync`, `integration:manage`).
- Added Encrypt-then-MAC secret encryption & PKCE helpers (`common/crypto.rs`) and rustls-capable HTTP/HTTPS transport (`common/http_client.rs`).
- Implemented unified `AccountingConnector` trait (`modules/integrations/`) with concrete adapters for **QuickBooks Online**, **Xero**, **DATEV** (including alias `datav`, validated against DATEV Developer API), **Zoho Books**, **Sage Business Cloud**, and **Exact Online**.
- Enforced dual-layer LLM security: AI assistants calling via MCP (`POST /mcp` or `--stdio`) must hold both scoped MCP token + RBAC permission AND per-integration `ai_read_enabled` / `ai_write_enabled` authorization.
- Added 13 REST/OpenAPI endpoints (`/integrations/providers`, `/organizations/{org_id}/integrations/...`) and 14 MCP tools (`integration_providers`, `integration_connect`, `integration_remote_read`, `integration_remote_write`, `integration_sync`, `integration_ai_permissions_update`, etc.).
- Built `/integrations` (`IntegrationsPage`) UI with provider cards, connection wizard, live LLM Read/Write permission toggles, remote read/write explorer, sync engine, and ID mappings viewer, and updated `McpPage` scopes.
- Added full end-to-end Rust + PostgreSQL + MCP + local mock Xero/QBO/DATEV HTTP tests (`integrations_tests.rs`) and Vitest coverage (`IntegrationsPage.test.tsx`).

## [0.5.0] - Financial Statements & Export Engine (2026-12-26)

### Added
- Added PostgreSQL migration `0011_add_reporting_permissions.sql` introducing `report:read` and `report:export` RBAC permissions.
- Implemented centralized `ReportingService` (`backend/src/modules/reporting/`) computed strictly from posted General Ledger entries with exact `rust_decimal::Decimal` arithmetic: Profit & Loss (with comparative variance & revenue percentages), Balance Sheet (verifying `Assets = Liabilities + Equity` including Current Period Earnings), and Cash Flow Statement (supporting both `indirect` and `direct` methods with cash reconciliation).
- Implemented pure-Rust multi-format exporter (`backend/src/common/export.rs`) generating CSV, OOXML Excel `.xlsx`, PDF 1.4, and JSON report payloads with organization, period, currency, and generation metadata.
- Exposed REST endpoints (`/reports/profit-and-loss`, `/reports/balance-sheet`, `/reports/cash-flow`, `/reports/export`) and MCP tools (`report_profit_and_loss`, `report_balance_sheet`, `report_cash_flow`, `report_export`).
- Built `/reports` (`ReportsPage`) dedicated Financial Reports hub in the React web app with Profit & Loss, Balance Sheet, Cash Flow (Indirect/Direct), Trial Balance, and AR/AP Aging tabs, interactive account-level GL drill-down modal, and one-click PDF/XLSX/CSV/JSON downloads.
- Added automated Rust/PostgreSQL/MCP integration tests (`reporting_tests.rs`), unit tests (`common::export::tests`), and Vitest UI tests (`ReportsPage.test.tsx`).

## [0.4.2] - Dedicated Accounts Receivable & Accounts Payable Sections (2026-12-26)

### Added
- Implemented backend AR/AP aging report builders (`build_aging_report` in `common/billing.rs`) and chronological customer/supplier ledger statement queries (`AccountsReceivableService::get_aging`, `get_customer_statement`, `AccountsPayableService::get_aging`, `get_supplier_statement`).
- Added REST endpoints (`GET /receivables/aging`, `/customers/{id}/statement`, `GET /payables/aging`, `/suppliers/{id}/statement`) and 4 MCP tools (`report_accounts_receivable`, `customer_statement_get`, `report_accounts_payable`, `supplier_statement_get`).
- Organized sidebar navigation into dedicated **Receivables & Payables**, **General Accounting**, and **Workspace & AI** sections and built `/receivables` (`AccountsReceivablePage`) and `/payables` (`AccountsPayablePage`) hubs with live Aging KPIs, Party Statements, and Invoices/Bills tabs.

## [0.4.1] - Banking & Bank Reconciliation (2026-12-26)

### Added
- Added PostgreSQL migration `0010_create_banking_and_reconciliation.sql` (`bank_accounts`, `bank_transactions` with unique `import_hash`, `bank_reconciliations`, `bank_reconciliation_matches`, and `banking:read`/`banking:manage` permissions).
- Implemented `BankingService` with bank account management, header-aware CSV/JSON statement imports with duplicate detection, auto-match, manual/partial matching, unmatching, auditable double-entry fee/interest adjustment journals, and zero-difference completion enforcement.
- Exposed 10 REST/OpenAPI endpoints (`/bank-accounts`, `/bank-reconciliations`, ...) and 12 MCP tools (`bank_*`, `bank_reconciliation_*`).
- Built `BankingPage` (`/banking`) interactive reconciliation UI, seeded demo bank statement & in-progress reconciliation in `seed_demo`, and added automated Rust, MCP, and Vitest tests.

## [0.4.0] - Accounts Receivable (Invoices) & Accounts Payable (Bills) (2026-12-26)

### Added
- Added PostgreSQL migration `0009_create_ap_ar_invoicing.sql` introducing `customers`, `suppliers`, `invoices`, `invoice_lines`, `bills`, `bill_lines`, `payments`, and fine-grained AP/AR RBAC permissions.
- Added shared exact-decimal billing calculations in `common/billing.rs` and atomic system posting (`JournalService::post_system_journal_tx`) / reversal (`JournalService::reverse_tx`) helpers ensuring double-entry invariants across invoice approval, customer payment, bill approval, supplier payment, and cancellations.
- Implemented `AccountsReceivableService` and `AccountsPayableService` alongside REST API endpoints (`/customers`, `/invoices`, `/suppliers`, `/bills`) and 23 MCP tools (`customer_*`, `invoice_*`, `supplier_*`, `bill_*`).
- Built `InvoicesPage` (`/sales/invoices`) and `BillsPage` (`/purchases/bills`) web UI workflows, seeded demo AP/AR records in `seed_demo`, and added automated Rust, PostgreSQL, MCP, and Vitest tests.

## [0.3.1] - Multi-Company Onboarding & Workspace Switching (2026-12-26)

### Added & Fixed
- Extended `OrganizationService::create` (`POST /api/v1/organizations` and MCP `organization_create`) with atomic optional `coa_template` (`ifrs_standard` / `us_gaap_standard`) and `generate_fiscal_year` bootstrapping so newly added companies can be worked on immediately.
- Fixed active organization cache selection race condition in `useActiveOrg` and expanded header fetching to 100 active companies.
- Added global `+ Add Company` shortcut and empty-state onboarding CTA in `AppShell` and `DashboardPage`, keyed `<Outlet />` by `activeOrgId` to prevent cross-company form state leakage, and added instant **Work on Company** switching on `OrganizationsPage` and `OrganizationDetailPage`.
- Added automated backend integration and Vitest coverage for creating multiple independent companies and switching between them.

## [0.3.0] - Multi-Currency & Multi-Language Support (2026-12-26)

### Added
- Added migration `0008_multi_currency_and_localization.sql` with expanded ISO 4217 currencies, `organization_currencies`, `exchange_rates`, `currency_revaluations`, journal FX rate provenance, regional formatting columns, and `currency:read`/`currency:manage` permissions.
- Implemented `CurrencyService` (`currencies/service.rs`) supporting dated/inverse exchange rate lookup, exact `Decimal` conversion, and automated unrealized FX gain/loss revaluation double-entry journals.
- Integrated automatic exchange rate resolution into `JournalService::create` while preserving original transaction currency & functional currency totals.
- Exposed REST endpoints (`/currencies/exchange-rates`, `/convert`, `/revalue`, `/auth/me/preferences`) and MCP tools (`currency_get_exchange_rate`, `currency_update_exchange_rate`, `currency_convert`, `currency_revaluation`).
- Added 5-language UI support (`en`, `ar` RTL, `es`, `fr`, `hi`), regional display formatters, multi-currency journal creation, and the Currencies & FX page.

## [0.2.0] - Phase 2: Core Double-Entry Accounting Engine (2026-12-26)

### Added
- Added PostgreSQL migration `0007_create_core_accounting.sql` with `chart_of_accounts`, `accounting_periods`, `journal_entries`, `journal_lines`, database-level double-entry & immutability triggers, and Phase 2 RBAC permissions.
- Implemented `chart_of_accounts`, `accounting_periods`, `journal_entries`, and `general_ledger` Rust services using `rust_decimal::Decimal`.
- Added REST endpoints and 27 Phase 2 MCP tools covering Chart of Accounts (with IFRS & US GAAP templates), Accounting Periods, Journal lifecycle/reversals, and General Ledger / Trial Balance.
- Added React pages for Chart of Accounts, Accounting Periods, Journal Entries, and General Ledger & Trial Balance, plus live ledger metrics on Dashboard and Phase 2 demo data in `seed_demo`.
- Added automated unit, PostgreSQL invariant, MCP, and frontend tests for Phase 2.

## [0.1.0] - Phase 1: Foundation (2026-12-26)

### Added
- Initialized repository structure (`backend/`, `frontend/`, `migrations/`, `docs/`, `docker/`, `scripts/`, `tests/`).
- Added versioned PostgreSQL migrations `0001` through `0005` covering tenants, users, RBAC roles/permissions, scoped MCP tokens, ISO 4217 currencies, organizations, organization settings, and immutable audit logs.
- Implemented Rust backend (`accounting-backend`) using Axum, Tokio, SQLx, Utoipa, Argon2id, and JSON-RPC 2.0 MCP server (Streamable HTTP + STDIO).
- Implemented REST API endpoints under `/api/v1` with OpenAPI documentation at `/docs`.
- Implemented React + TypeScript + Vite + Tailwind CSS web application for authentication, tenant overview, organization management, MCP token management, and audit log viewing.
- Added comprehensive automated tests across Rust unit utilities, REST API endpoints, RBAC/per-organization overrides, all 11 MCP tools, resources, prompts, live STDIO subprocess transport, and frontend Vitest + React Testing Library suites, unified behind `make test` and `scripts/test.sh`.
- Added idempotent `seed_demo` CLI (`make seed`) populating multi-tenant demo entities, RBAC team members, scoped MCP tokens, and web/MCP audit events, plus entity profile editing and audit log pagination/filtering in the web UI.
- Fixed Vite dev proxy IPv4 target (`127.0.0.1:8080` instead of `localhost` IPv6 `::1` mismatch on macOS) and added persistent multi-layer error logging: PostgreSQL `error_logs` (`0006_create_error_logs.sql`) with automatic secret redaction, `logs/backend.log` & `logs/error.log` + panic hook, Axum HTTP & MCP error capture middleware, React `ErrorBoundary` + global error ingestion, `error_log_list`/`error_log_resolve` MCP tools, and the Error Logs UI page.
