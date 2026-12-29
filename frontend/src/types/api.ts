export interface UserProfile {
  id: string;
  email: string;
  full_name: string;
  preferred_language: string;
  is_active: boolean;
  is_super_admin: boolean;
  last_login_at: string | null;
  created_at: string;
}

export interface Tenant {
  id: string;
  name: string;
  slug: string;
  status: string;
  plan: string;
  settings: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface TenantSummary {
  id: string;
  name: string;
  slug: string;
  role_slug: string;
}

export interface AuthResponse {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in: number;
  user: UserProfile;
  tenant: Tenant;
  permissions: string[];
}

export interface MeResponse {
  user: UserProfile;
  tenant: Tenant;
  permissions: string[];
  available_tenants: TenantSummary[];
}

export interface Currency {
  code: string;
  name: string;
  symbol: string;
  decimal_places: number;
  is_active: boolean;
}

export interface Organization {
  id: string;
  tenant_id: string;
  name: string;
  code: string;
  legal_name: string;
  tax_id: string | null;
  country_code: string;
  functional_currency: string;
  status: "active" | "archived";
  archived_at: string | null;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface OrganizationSettings {
  organization_id: string;
  tenant_id: string;
  default_language: string;
  timezone: string;
  date_format: string;
  number_format: string;
  fiscal_year_start_month: number;
  accounting_basis: "accrual" | "cash";
  accounting_framework: "ifrs" | "ifrs_sme" | "us_gaap" | "local";
  require_journal_approval: boolean;
  extra_settings: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface OrganizationDetail extends Organization {
  settings: OrganizationSettings;
}

export interface PaginatedResponse<T> {
  items: T[];
  page: number;
  per_page: number;
  total: number;
}

export interface TenantMember {
  id: string;
  tenant_id: string;
  user_id: string;
  email: string;
  full_name: string;
  role_id: string;
  role_slug: string;
  role_name: string;
  status: string;
  created_at: string;
}

export interface RoleWithPermissions {
  id: string;
  tenant_id: string | null;
  name: string;
  slug: string;
  description: string;
  is_system: boolean;
  created_at: string;
  permissions: string[];
}

export interface Permission {
  id: string;
  code: string;
  module: string;
  description: string;
}

export interface McpTokenRecord {
  id: string;
  tenant_id: string;
  user_id: string;
  name: string;
  token_prefix: string;
  scopes: string[];
  allowed_organization_ids: string[] | null;
  is_service_account: boolean;
  expires_at: string | null;
  revoked_at: string | null;
  last_used_at: string | null;
  created_at: string;
}

export interface CreateMcpTokenResponse {
  token: McpTokenRecord;
  plaintext_token: string;
}

export interface AuditLog {
  id: string;
  tenant_id: string;
  organization_id: string | null;
  user_id: string | null;
  action: string;
  resource_type: string;
  resource_id: string | null;
  previous_values: Record<string, unknown> | null;
  new_values: Record<string, unknown> | null;
  source_interface: string;
  mcp_client_name: string | null;
  mcp_token_id: string | null;
  created_at: string;
}

export interface ErrorLog {
  id: string;
  tenant_id: string | null;
  organization_id: string | null;
  user_id: string | null;
  severity: "warn" | "error" | "critical";
  source: string;
  error_code: string;
  http_status: number | null;
  method: string | null;
  path: string | null;
  request_id: string | null;
  message: string;
  details: Record<string, unknown>;
  user_agent: string | null;
  ip_address: string | null;
  resolved: boolean;
  resolved_at: string | null;
  created_at: string;
}

export type AccountType =
  | "assets"
  | "liabilities"
  | "equity"
  | "revenue"
  | "expenses"
  | "cost_of_goods_sold"
  | "other_income"
  | "other_expenses";

export interface Account {
  id: string;
  tenant_id: string;
  organization_id: string;
  parent_id: string | null;
  code: string;
  name: string;
  account_type: AccountType;
  normal_balance: "debit" | "credit";
  currency_code: string | null;
  tax_classification: string | null;
  reporting_classification: string | null;
  description: string;
  opening_balance: string;
  is_active: boolean;
  is_system: boolean;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface AccountBalance {
  account_id: string;
  code: string;
  name: string;
  account_type: AccountType;
  normal_balance: "debit" | "credit";
  opening_balance: string;
  debit_total: string;
  credit_total: string;
  net_balance: string;
}

export interface AccountingPeriod {
  id: string;
  tenant_id: string;
  organization_id: string;
  name: string;
  period_type: "monthly" | "quarterly" | "annual" | "custom";
  fiscal_year: number;
  start_date: string;
  end_date: string;
  status: "open" | "locked" | "closed";
  closed_at: string | null;
  closed_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface JournalLine {
  id: string;
  tenant_id: string;
  organization_id: string;
  journal_entry_id: string;
  line_number: number;
  account_id: string;
  account_code: string;
  account_name: string;
  description: string;
  currency_code: string;
  debit_amount: string;
  credit_amount: string;
  functional_debit: string;
  functional_credit: string;
  created_at: string;
}

export interface JournalEntry {
  id: string;
  tenant_id: string;
  organization_id: string;
  journal_number: string;
  transaction_date: string;
  posting_date: string;
  period_id: string;
  currency_code: string;
  exchange_rate: string;
  exchange_rate_date: string | null;
  exchange_rate_source: string;
  reference_number: string | null;
  description: string;
  source_type: string;
  source_id: string | null;
  reversed_journal_id: string | null;
  reversed_by_journal_id: string | null;
  status: "draft" | "pending_approval" | "approved" | "posted" | "reversed";
  total_debit: string;
  total_credit: string;
  created_by: string | null;
  approved_by: string | null;
  approved_at: string | null;
  posted_by: string | null;
  posted_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface JournalEntryDetail extends JournalEntry {
  lines: JournalLine[];
}

export interface GeneralLedgerEntry {
  line_id: string;
  journal_entry_id: string;
  journal_number: string;
  posting_date: string;
  transaction_date: string;
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: string;
  journal_description: string;
  line_description: string;
  currency_code: string;
  functional_debit: string;
  functional_credit: string;
  journal_status: string;
  posted_at: string | null;
}

export interface TrialBalanceLine {
  account_id: string;
  code: string;
  name: string;
  account_type: string;
  normal_balance: string;
  debit_total: string;
  credit_total: string;
  ending_debit: string;
  ending_credit: string;
}

export interface TrialBalanceReport {
  organization_id: string;
  as_of_date: string | null;
  lines: TrialBalanceLine[];
  total_debits: string;
  total_credits: string;
  total_ending_debits: string;
  total_ending_credits: string;
  is_balanced: boolean;
}

export interface AccountingSummary {
  organization_id: string;
  currency_code: string;
  total_assets: string;
  total_liabilities: string;
  total_equity: string;
  total_revenue: string;
  total_expenses: string;
  net_profit: string;
  posted_journal_count: number;
  draft_journal_count: number;
  trial_balance_balanced: boolean;
}

export interface ExchangeRate {
  id: string;
  tenant_id: string;
  organization_id: string | null;
  from_currency: string;
  to_currency: string;
  rate: string;
  effective_date: string;
  rate_type: string;
  source: string;
  created_by: string | null;
  created_at: string;
}

export interface ResolvedExchangeRate {
  from_currency: string;
  to_currency: string;
  rate: string;
  effective_date: string;
  source: string;
  is_inverse: boolean;
}

export interface ConvertCurrencyResponse {
  original_amount: string;
  from_currency: string;
  converted_amount: string;
  to_currency: string;
  rate_used: string;
  effective_date: string;
  source: string;
}

export interface CurrencyRevaluation {
  id: string;
  tenant_id: string;
  organization_id: string;
  revaluation_date: string;
  foreign_currency: string;
  functional_currency: string;
  closing_rate: string;
  unrealized_gain_loss: string;
  journal_entry_id: string | null;
  created_by: string | null;
  created_at: string;
}

export interface Customer {
  id: string;
  tenant_id: string;
  organization_id: string;
  code: string;
  name: string;
  legal_name: string | null;
  email: string | null;
  phone: string | null;
  tax_id: string | null;
  billing_address: string;
  currency_code: string | null;
  payment_terms_days: number;
  receivable_account_id: string | null;
  notes: string;
  is_active: boolean;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface PaymentRecord {
  id: string;
  tenant_id: string;
  organization_id: string;
  payment_number: string;
  payment_type: "customer_receipt" | "supplier_payment";
  invoice_id: string | null;
  bill_id: string | null;
  payment_date: string;
  currency_code: string;
  exchange_rate: string;
  amount: string;
  functional_amount: string;
  payment_method: string;
  reference: string | null;
  notes: string;
  cash_account_id: string;
  journal_entry_id: string;
  created_by: string | null;
  created_at: string;
}

export interface InvoiceLine {
  id: string;
  tenant_id: string;
  organization_id: string;
  invoice_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_amount: string;
  line_subtotal: string;
  line_total: string;
  revenue_account_id: string;
  tax_code_id?: string | null;
  inventory_item_id?: string | null;
  revenue_account_code: string;
  revenue_account_name: string;
  created_at: string;
}

export interface Invoice {
  id: string;
  tenant_id: string;
  organization_id: string;
  customer_id: string;
  customer_name: string;
  invoice_number: string;
  reference_number: string | null;
  issue_date: string;
  due_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  amount_paid: string;
  functional_total: string;
  status: "draft" | "approved" | "sent" | "partially_paid" | "paid" | "cancelled";
  notes: string;
  receivable_account_id: string | null;
  journal_entry_id: string | null;
  created_by: string | null;
  approved_by: string | null;
  approved_at: string | null;
  sent_at: string | null;
  cancelled_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface InvoiceDetail extends Invoice {
  lines: InvoiceLine[];
  payments: PaymentRecord[];
}

export interface Supplier {
  id: string;
  tenant_id: string;
  organization_id: string;
  code: string;
  name: string;
  legal_name: string | null;
  email: string | null;
  phone: string | null;
  tax_id: string | null;
  billing_address: string;
  currency_code: string | null;
  payment_terms_days: number;
  payable_account_id: string | null;
  default_expense_account_id: string | null;
  notes: string;
  is_active: boolean;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface BillLine {
  id: string;
  tenant_id: string;
  organization_id: string;
  bill_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_amount: string;
  line_subtotal: string;
  line_total: string;
  expense_account_id: string;
  tax_code_id?: string | null;
  inventory_item_id?: string | null;
  expense_account_code: string;
  expense_account_name: string;
  created_at: string;
}

export interface Bill {
  id: string;
  tenant_id: string;
  organization_id: string;
  supplier_id: string;
  supplier_name: string;
  bill_number: string;
  supplier_invoice_number: string | null;
  issue_date: string;
  due_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  amount_paid: string;
  functional_total: string;
  status: "draft" | "approved" | "partially_paid" | "paid" | "cancelled";
  notes: string;
  payable_account_id: string | null;
  journal_entry_id: string | null;
  created_by: string | null;
  approved_by: string | null;
  approved_at: string | null;
  cancelled_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface BillDetail extends Bill {
  lines: BillLine[];
  payments: PaymentRecord[];
}

export interface BankAccount {
  id: string;
  tenant_id: string;
  organization_id: string;
  account_name: string;
  account_code: string;
  bank_name: string;
  account_number_last4: string;
  currency_code: string;
  gl_account_id: string;
  gl_account_code: string;
  gl_account_name: string;
  opening_balance: string;
  is_active: boolean;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface BankTransaction {
  id: string;
  tenant_id: string;
  organization_id: string;
  bank_account_id: string;
  transaction_date: string;
  description: string;
  reference: string | null;
  amount: string;
  currency_code: string;
  external_id: string | null;
  status: "unmatched" | "matched" | "reconciled";
  matched_amount: string;
  reconciliation_id: string | null;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface BankTransactionImportResult {
  imported_count: number;
  duplicate_skipped_count: number;
  transactions: BankTransaction[];
}

export interface BankReconciliation {
  id: string;
  tenant_id: string;
  organization_id: string;
  bank_account_id: string;
  statement_start_date: string;
  statement_end_date: string;
  opening_balance: string;
  statement_ending_balance: string;
  cleared_balance: string;
  difference: string;
  status: "in_progress" | "completed" | "cancelled";
  notes: string;
  started_by: string | null;
  completed_by: string | null;
  completed_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface BankReconciliationMatchView {
  id: string;
  reconciliation_id: string;
  bank_transaction_id: string;
  bank_transaction_date: string;
  bank_description: string;
  bank_amount: string;
  journal_line_id: string;
  journal_entry_id: string;
  journal_number: string;
  posting_date: string;
  journal_description: string;
  matched_amount: string;
  match_type: string;
  created_at: string;
}

export interface UnreconciledGlLine {
  journal_line_id: string;
  journal_entry_id: string;
  journal_number: string;
  posting_date: string;
  description: string;
  reference_number: string | null;
  signed_amount: string;
  already_matched_amount: string;
  remaining_amount: string;
}

export interface ReconciliationDetail extends BankReconciliation {
  bank_account: BankAccount;
  matches: BankReconciliationMatchView[];
  unmatched_bank_transactions: BankTransaction[];
  unreconciled_gl_lines: UnreconciledGlLine[];
}

export interface AgingBuckets {
  current: string;
  days_1_30: string;
  days_31_60: string;
  days_61_90: string;
  days_90_plus: string;
  total: string;
}

export interface AgingPartySummary {
  party_id: string;
  party_code: string;
  party_name: string;
  document_count: number;
  buckets: AgingBuckets;
}

export interface AgingDocumentItem {
  document_id: string;
  document_number: string;
  party_id: string;
  party_name: string;
  issue_date: string;
  due_date: string;
  days_overdue: number;
  bucket: string;
  currency_code: string;
  total_amount: string;
  amount_paid: string;
  outstanding_amount: string;
  functional_outstanding: string;
  status: string;
}

export interface AgingReport {
  organization_id: string;
  functional_currency: string;
  as_of_date: string;
  summary: AgingBuckets;
  parties: AgingPartySummary[];
  documents: AgingDocumentItem[];
}

export interface StatementEntry {
  entry_date: string;
  entry_type: string;
  reference: string;
  description: string;
  currency_code: string;
  debit_amount: string;
  credit_amount: string;
  running_balance: string;
  status: string;
}

export interface PartyStatement {
  organization_id: string;
  party_id: string;
  party_code: string;
  party_name: string;
  currency_code: string;
  start_date: string | null;
  end_date: string | null;
  total_invoiced: string;
  total_paid: string;
  closing_balance: string;
  entries: StatementEntry[];
}

export interface StatementAccountLine {
  account_id: string | null;
  code: string;
  name: string;
  account_type: string;
  reporting_classification: string | null;
  amount: string;
  comparative_amount: string | null;
  variance: string | null;
  percentage_of_revenue: string | null;
}

export interface ProfitAndLossReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  from_date: string;
  to_date: string;
  compare_from_date: string | null;
  compare_to_date: string | null;
  revenue_lines: StatementAccountLine[];
  cogs_lines: StatementAccountLine[];
  operating_expense_lines: StatementAccountLine[];
  other_income_lines: StatementAccountLine[];
  other_expense_lines: StatementAccountLine[];
  total_revenue: string;
  total_cogs: string;
  gross_profit: string;
  gross_margin_percent: string | null;
  total_operating_expenses: string;
  operating_income: string;
  total_other_income: string;
  total_other_expenses: string;
  net_profit: string;
  comparative_net_profit: string | null;
  net_margin_percent: string | null;
}

export interface BalanceSheetReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  as_of_date: string;
  comparative_as_of_date: string | null;
  current_assets: StatementAccountLine[];
  non_current_assets: StatementAccountLine[];
  current_liabilities: StatementAccountLine[];
  non_current_liabilities: StatementAccountLine[];
  equity_lines: StatementAccountLine[];
  total_current_assets: string;
  total_non_current_assets: string;
  total_assets: string;
  total_current_liabilities: string;
  total_non_current_liabilities: string;
  total_liabilities: string;
  current_period_earnings: string;
  total_equity: string;
  total_liabilities_and_equity: string;
  comparative_total_assets: string | null;
  is_balanced: boolean;
}

export interface CashFlowLine {
  label: string;
  account_code: string | null;
  amount: string;
}

export interface CashFlowReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  method: string;
  from_date: string;
  to_date: string;
  operating_activities: CashFlowLine[];
  investing_activities: CashFlowLine[];
  financing_activities: CashFlowLine[];
  net_cash_from_operating: string;
  net_cash_from_investing: string;
  net_cash_from_financing: string;
  net_change_in_cash: string;
  opening_cash_balance: string;
  closing_cash_balance: string;
  reconciles_to_cash: boolean;
}

export interface ProviderCatalogEntry {
  provider: string;
  aliases: string[];
  display_name: string;
  auth_type: string;
  authorize_url: string;
  token_url: string;
  default_api_base: string;
  sandbox_api_base: string | null;
  default_scopes: string[];
  required_headers: string[];
  supported_entities: string[];
  supports_read: boolean;
  supports_write: boolean;
  documentation_notes: string;
}

export interface IntegrationRecord {
  id: string;
  tenant_id: string;
  organization_id: string;
  provider: string;
  display_name: string;
  environment: "production" | "sandbox" | "custom";
  api_base_url: string | null;
  external_realm_id: string | null;
  status: "connected" | "disconnected" | "error" | "expired";
  ai_read_enabled: boolean;
  ai_write_enabled: boolean;
  config: Record<string, unknown>;
  last_sync_at: string | null;
  last_error: string | null;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface IntegrationCredentialSummary {
  client_id: string | null;
  has_client_secret: boolean;
  has_access_token: boolean;
  has_refresh_token: boolean;
  token_type: string;
  expires_at: string | null;
  scopes: string[];
  extra_headers: Record<string, string>;
}

export interface IntegrationSyncJob {
  id: string;
  integration_id: string;
  direction: string;
  entity_types: string[];
  status: string;
  records_processed: number;
  records_created: number;
  records_updated: number;
  records_failed: number;
  source_interface: string;
  summary: Record<string, unknown>;
  started_at: string;
  completed_at: string | null;
}

export interface IntegrationSyncLog {
  id: string;
  sync_job_id: string | null;
  level: string;
  entity_type: string | null;
  external_entity_id: string | null;
  local_entity_id: string | null;
  message: string;
  created_at: string;
}

export interface IntegrationMapping {
  id: string;
  integration_id: string;
  entity_type: string;
  local_entity_id: string;
  external_entity_id: string;
  external_code: string | null;
  external_name: string | null;
  last_synced_at: string;
}

export interface IntegrationDetail {
  integration: IntegrationRecord;
  credentials: IntegrationCredentialSummary | null;
  recent_jobs: IntegrationSyncJob[];
  recent_logs: IntegrationSyncLog[];
  mappings_count: number;
}

export interface ConnectionHealth {
  provider: string;
  connected: boolean;
  reachable: boolean;
  status_code: number;
  external_realm_id: string | null;
  sample_account_count: number;
  message: string;
}

export interface RemoteReadResponse {
  integration_id: string;
  provider: string;
  entity_type: string;
  count: number;
  records: Array<Record<string, unknown>>;
}

export interface RemoteWriteResponse {
  integration_id: string;
  provider: string;
  entity_type: string;
  external_entity_id: string;
  local_entity_id: string | null;
  status: string;
  raw_response: Record<string, unknown>;
}

export interface InventoryItem {
  id: string;
  tenant_id: string;
  organization_id: string;
  sku: string;
  name: string;
  description: string;
  unit_of_measure: string;
  valuation_method: string;
  quantity_on_hand: string;
  unit_cost: string;
  total_value: string;
  sale_price: string;
  reorder_point: string;
  inventory_account_id: string | null;
  cogs_account_id: string | null;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface InventoryMovement {
  id: string;
  tenant_id: string;
  organization_id: string;
  item_id: string;
  movement_number: string;
  movement_type: string;
  movement_date: string;
  quantity: string;
  unit_cost: string;
  total_cost: string;
  quantity_after: string;
  avg_cost_after: string;
  reference: string | null;
  notes: string;
  offset_account_id: string | null;
  journal_entry_id: string | null;
  created_at: string;
}

export interface InventoryValuationSummary {
  organization_id: string;
  currency_code: string;
  total_skus: number;
  total_units: string;
  total_valuation: string;
  low_stock_count: number;
  items: InventoryItem[];
}

export interface Employee {
  id: string;
  tenant_id: string;
  organization_id: string;
  employee_code: string;
  full_name: string;
  email: string | null;
  department: string;
  job_title: string;
  pay_frequency: string;
  currency_code: string;
  base_salary: string;
  tax_rate_percent: string;
  deduction_amount: string;
  employer_tax_rate_percent: string;
  expense_account_id: string | null;
  status: string;
  hired_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface PayrollRun {
  id: string;
  tenant_id: string;
  organization_id: string;
  run_number: string;
  period_start: string;
  period_end: string;
  pay_date: string;
  currency_code: string;
  status: string;
  total_gross: string;
  total_employee_taxes: string;
  total_deductions: string;
  total_net: string;
  total_employer_taxes: string;
  accrual_journal_entry_id: string | null;
  payment_journal_entry_id: string | null;
  notes: string;
  approved_at: string | null;
  paid_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface PayrollRunLine {
  id: string;
  payroll_run_id: string;
  employee_id: string;
  employee_code: string;
  employee_name: string;
  gross_pay: string;
  bonus: string;
  employee_tax: string;
  other_deductions: string;
  net_pay: string;
  employer_tax: string;
}

export interface PayrollRunDetail extends PayrollRun {
  lines: PayrollRunLine[];
}

export interface TaxComponentSpec {
  code: string;
  name: string;
  rate: string;
}

export interface CountryDefaultTaxSpec {
  code: string;
  name: string;
  tax_type: string;
  applies_to: string;
  is_reverse_charge: boolean;
  rate: string;
  hsn_sac_category: string;
  description: string;
  components: TaxComponentSpec[];
}

export interface CountryTaxRegimeInfo {
  country_code: string;
  country_name: string;
  regime: string;
  tax_authority: string;
  statutory_id_label: string;
  return_form_name: string;
  compliance_disclaimer: string;
  default_codes: CountryDefaultTaxSpec[];
}

export interface OrganizationTaxProfile {
  organization_id: string;
  organization_name: string;
  country_code: string;
  tax_id: string | null;
  currency_code: string;
  regime_info: CountryTaxRegimeInfo;
  active_tax_codes: number;
}

export interface TaxCode {
  id: string;
  tenant_id: string;
  organization_id: string;
  code: string;
  name: string;
  tax_type: string;
  country_code: string;
  applies_to: string;
  is_reverse_charge: boolean;
  is_compound: boolean;
  hsn_sac_category: string;
  description: string;
  output_account_id: string | null;
  input_account_id: string | null;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface TaxRateVersion {
  id: string;
  tax_id: string;
  rate: string;
  components: TaxComponentSpec[];
  effective_from: string;
  effective_to: string | null;
  notes: string;
  created_at: string;
}

export interface TaxCodeWithRate extends TaxCode {
  current_rate: string | null;
  current_components: TaxComponentSpec[] | null;
  current_effective_from: string | null;
}

export interface TaxCodeDetail extends TaxCode {
  rates: TaxRateVersion[];
}

export interface CalculatedTaxComponent {
  code: string;
  name: string;
  rate: string;
  amount: string;
}

export interface CalculateTaxResponse {
  tax_id: string;
  tax_code: string;
  tax_name: string;
  country_code: string;
  effective_from: string;
  rate: string;
  net_amount: string;
  tax_amount: string;
  gross_amount: string;
  is_reverse_charge: boolean;
  components: CalculatedTaxComponent[];
}

export interface TaxReturnBox {
  box_code: string;
  label: string;
  amount: string;
  category: string;
}

export interface TaxReturn {
  id: string;
  tenant_id: string;
  organization_id: string;
  return_number: string;
  country_code: string;
  regime: string;
  form_name: string;
  period_start: string;
  period_end: string;
  currency_code: string;
  status: string;
  taxable_sales_total: string;
  output_tax_total: string;
  taxable_purchases_total: string;
  input_tax_total: string;
  reverse_charge_tax_total: string;
  net_tax_payable: string;
  return_boxes: TaxReturnBox[];
  settlement_journal_entry_id: string | null;
  notes: string;
  filed_at: string | null;
  paid_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface LedgerActivityAccountRow {
  account_id: string;
  code: string;
  name: string;
  account_type: string;
  normal_balance: string;
  opening_balance: string;
  transaction_count: number;
  journal_line_count: number;
  debit_total: string;
  credit_total: string;
  net_change: string;
  closing_balance: string;
  last_transaction_date: string | null;
}

export interface LedgerActivityReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  from_date: string;
  to_date: string;
  active_ledger_count: number;
  total_transaction_count: number;
  total_debits: string;
  total_credits: string;
  accounts: LedgerActivityAccountRow[];
}

export interface AuditControlCheck {
  check_code: string;
  title: string;
  category: string;
  status: "passed" | "warning" | "failed";
  summary: string;
  issue_count: number;
}

export interface AuditFinding {
  finding_key: string;
  category: string;
  severity: "critical" | "high" | "medium" | "low" | "info";
  title: string;
  description: string;
  recommendation: string;
  resource_type: string | null;
  resource_id: string | null;
  reference: string | null;
  amount: string | null;
  currency_code: string | null;
  event_date: string | null;
  workpaper_status: string;
  auditor_notes: string;
}

export interface AuditWorkpaper {
  id: string;
  tenant_id: string;
  organization_id: string;
  finding_key: string;
  category: string;
  severity: string;
  status: string;
  title: string;
  resource_type: string | null;
  resource_id: string | null;
  auditor_notes: string;
  reviewed_by: string | null;
  reviewed_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface AuditWorkbenchReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  health_score: number;
  controls_passed: number;
  total_controls: number;
  open_findings_count: number;
  cleared_findings_count: number;
  mcp_assisted_events_count: number;
  generated_at: string;
  control_checks: AuditControlCheck[];
  findings: AuditFinding[];
  workpapers: AuditWorkpaper[];
}

export interface ProvenanceJournalSummary {
  journal_id: string;
  journal_number: string;
  posting_date: string;
  status: string;
  description: string;
  total_debit: string;
  total_credit: string;
  is_balanced: boolean;
  line_count: number;
}

export interface AuditProvenanceChain {
  organization_id: string;
  resource_type: string;
  resource_id: string;
  document_number: string | null;
  document_status: string | null;
  document_amount: string | null;
  journal: ProvenanceJournalSummary | null;
  audit_events: AuditLog[];
  workpapers: AuditWorkpaper[];
}

export interface Quote {
  id: string;
  tenant_id: string;
  organization_id: string;
  customer_id: string;
  customer_name: string;
  quote_number: string;
  reference_number: string | null;
  issue_date: string;
  expiry_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  functional_total: string;
  status: string;
  notes: string;
  converted_invoice_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface QuoteLine {
  id: string;
  quote_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string | null;
  line_subtotal: string;
  tax_amount: string;
  line_total: string;
  revenue_account_id: string;
  inventory_item_id: string | null;
}

export interface QuoteDetail {
  quote: Quote;
  lines: QuoteLine[];
}

export interface PurchaseOrder {
  id: string;
  tenant_id: string;
  organization_id: string;
  supplier_id: string;
  supplier_name: string;
  po_number: string;
  reference_number: string | null;
  issue_date: string;
  expected_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  functional_total: string;
  status: string;
  notes: string;
  converted_bill_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface PurchaseOrderLine {
  id: string;
  purchase_order_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string | null;
  line_subtotal: string;
  tax_amount: string;
  line_total: string;
  expense_account_id: string;
  inventory_item_id: string | null;
}

export interface PurchaseOrderDetail {
  purchase_order: PurchaseOrder;
  lines: PurchaseOrderLine[];
}

export interface CreditNote {
  id: string;
  tenant_id: string;
  organization_id: string;
  credit_type: "sales_credit" | "vendor_credit";
  credit_note_number: string;
  customer_id: string | null;
  supplier_id: string | null;
  party_name: string;
  invoice_id: string | null;
  bill_id: string | null;
  reference_number: string | null;
  issue_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  amount_applied: string;
  functional_total: string;
  status: string;
  reason: string;
  journal_entry_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreditNoteLine {
  id: string;
  credit_note_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string | null;
  line_subtotal: string;
  tax_amount: string;
  line_total: string;
  account_id: string;
}

export interface CreditNoteApplication {
  id: string;
  credit_note_id: string;
  target_type: "invoice" | "bill";
  target_id: string;
  applied_amount: string;
  applied_date: string;
  created_at: string;
}

export interface CreditNoteDetail {
  credit_note: CreditNote;
  lines: CreditNoteLine[];
  applications: CreditNoteApplication[];
}

export interface BankRule {
  id: string;
  tenant_id: string;
  organization_id: string;
  name: string;
  priority: number;
  direction: "any" | "inflow" | "outflow";
  match_field: "description" | "reference" | "any";
  match_operator: "contains" | "equals" | "starts_with";
  match_value: string;
  min_amount: string | null;
  max_amount: string | null;
  target_account_id: string;
  target_account_code: string;
  target_account_name: string;
  tax_code_id: string | null;
  auto_create_journal: boolean;
  is_active: boolean;
  applied_count: number;
  created_at: string;
  updated_at: string;
}

export interface ApplyBankRulesResult {
  bank_account_id: string;
  matched_count: number;
  matches: Array<{
    bank_transaction_id: string;
    rule_id: string;
    rule_name: string;
    description: string;
    amount: string;
    journal_entry_id: string | null;
  }>;
}

export interface RecurringTemplateLine {
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id?: string | null;
  account_id: string;
  inventory_item_id?: string | null;
}

export interface RecurringTemplate {
  id: string;
  tenant_id: string;
  organization_id: string;
  name: string;
  template_type: "invoice" | "bill";
  customer_id: string | null;
  supplier_id: string | null;
  party_name: string;
  frequency: "weekly" | "biweekly" | "monthly" | "quarterly" | "yearly";
  start_date: string;
  next_run_date: string;
  end_date: string | null;
  auto_approve: boolean;
  currency_code: string | null;
  notes: string;
  lines_json: RecurringTemplateLine[];
  is_active: boolean;
  runs_count: number;
  last_run_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface RunDueTemplatesResult {
  as_of_date: string;
  generated_count: number;
  generated: Array<{
    template_id: string;
    template_name: string;
    document_type: string;
    document_id: string;
    document_number: string;
    status: string;
    total_amount: string;
  }>;
}

export interface FixedAsset {
  id: string;
  tenant_id: string;
  organization_id: string;
  asset_code: string;
  name: string;
  category: string;
  purchase_date: string;
  in_service_date: string;
  purchase_cost: string;
  salvage_value: string;
  useful_life_months: number;
  depreciation_method: "straight_line" | "declining_balance";
  accumulated_depreciation: string;
  net_book_value: string;
  asset_account_id: string;
  depreciation_expense_account_id: string;
  accumulated_depreciation_account_id: string;
  status: "active" | "fully_depreciated" | "disposed";
  disposal_date: string | null;
  disposal_proceeds: string | null;
  last_depreciation_date: string | null;
  created_at: string;
  updated_at: string;
}

export interface AssetDepreciationEntry {
  id: string;
  asset_id: string;
  depreciation_date: string;
  amount: string;
  accumulated_after: string;
  book_value_after: string;
  journal_entry_id: string;
  created_at: string;
}

export interface FixedAssetDetail {
  asset: FixedAsset;
  depreciation_entries: AssetDepreciationEntry[];
}

export interface RunDepreciationResult {
  depreciation_date: string;
  processed_count: number;
  total_depreciation: string;
  journal_entry_ids: string[];
}

export interface Budget {
  id: string;
  tenant_id: string;
  organization_id: string;
  name: string;
  fiscal_year: number;
  currency_code: string;
  status: string;
  notes: string;
  created_at: string;
  updated_at: string;
}

export interface BudgetLine {
  id: string;
  budget_id: string;
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: string;
  month_index: number;
  budget_amount: string;
}

export interface BudgetDetail {
  budget: Budget;
  lines: BudgetLine[];
}

export interface BudgetVarianceRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: string;
  budget_amount: string;
  actual_amount: string;
  variance_amount: string;
  variance_percent: string | null;
  favorable: boolean;
}

export interface BudgetVsActualReport {
  budget_id: string;
  budget_name: string;
  fiscal_year: number;
  through_month: number;
  currency_code: string;
  total_budget_revenue: string;
  total_actual_revenue: string;
  total_budget_expense: string;
  total_actual_expense: string;
  rows: BudgetVarianceRow[];
}

export interface CashFlowForecastHorizon {
  horizon_days: number;
  label: string;
  end_date: string;
  expected_ar_inflows: string;
  expected_recurring_inflows: string;
  expected_ap_outflows: string;
  expected_recurring_outflows: string;
  total_inflows: string;
  total_outflows: string;
  net_cash_flow: string;
  projected_ending_cash: string;
}

export interface CashFlowForecastReport {
  organization_id: string;
  organization_name: string;
  currency_code: string;
  as_of_date: string;
  current_cash_balance: string;
  horizons: CashFlowForecastHorizon[];
}

export interface DocumentRecord {
  id: string;
  tenant_id: string;
  organization_id: string;
  category: string;
  file_name: string;
  mime_type: string;
  file_size: number;
  sha256_hash: string;
  storage_key: string;
  ocr_status: "uploaded" | "processing" | "extracted" | "reviewed" | "converted_to_bill" | "failed";
  ocr_engine: string | null;
  extracted_text: string | null;
  confidence_score: string | null;
  duplicate_bill_id: string | null;
  linked_bill_id: string | null;
  error_message: string | null;
  uploaded_by: string;
  processed_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface ExtractedLineItem {
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  line_total: string;
  expense_account_id?: string | null;
  tax_code_id?: string | null;
}

export interface DocumentExtraction {
  id: string;
  tenant_id: string;
  organization_id: string;
  document_id: string;
  matched_supplier_id: string | null;
  supplier_name: string | null;
  supplier_tax_id: string | null;
  invoice_number: string | null;
  issue_date: string | null;
  due_date: string | null;
  currency_code: string | null;
  subtotal: string | null;
  tax_total: string | null;
  total_amount: string | null;
  line_items_json: ExtractedLineItem[];
  field_confidences: Record<string, number>;
  validation_warnings: string[];
  engine_version: string;
  created_at: string;
  updated_at: string;
}

export interface DocumentDetail {
  document: DocumentRecord;
  extraction: DocumentExtraction | null;
}

export interface DebitNote {
  id: string;
  tenant_id: string;
  organization_id: string;
  debit_type: "vendor_debit" | "sales_debit";
  debit_note_number: string;
  customer_id: string | null;
  supplier_id: string | null;
  party_name: string;
  invoice_id: string | null;
  bill_id: string | null;
  reference_number: string | null;
  issue_date: string;
  currency_code: string;
  exchange_rate: string;
  subtotal: string;
  tax_total: string;
  total_amount: string;
  amount_applied: string;
  functional_total: string;
  status: string;
  reason: string;
  control_account_id: string | null;
  journal_entry_id: string | null;
  created_by: string;
  approved_by: string | null;
  approved_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface DebitNoteLine {
  id: string;
  debit_note_id: string;
  line_number: number;
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string | null;
  line_subtotal: string;
  tax_amount: string;
  line_total: string;
  account_id: string;
}

export interface DebitNoteApplication {
  id: string;
  debit_note_id: string;
  target_type: string;
  target_id: string;
  applied_amount: string;
  applied_date: string;
  applied_by: string;
  created_at: string;
}

export interface DebitNoteDetail {
  debit_note: DebitNote;
  lines: DebitNoteLine[];
  applications: DebitNoteApplication[];
}

export interface PaymentVoucher {
  id: string;
  tenant_id: string;
  organization_id: string;
  payment_number: string;
  payment_type: "supplier_payment" | "customer_receipt";
  invoice_id: string | null;
  invoice_number: string | null;
  bill_id: string | null;
  bill_number: string | null;
  customer_id: string | null;
  customer_name: string | null;
  supplier_id: string | null;
  supplier_name: string | null;
  payment_date: string;
  currency_code: string;
  exchange_rate: string;
  amount: string;
  functional_amount: string;
  payment_method: string;
  reference: string | null;
  notes: string;
  cash_account_id: string;
  cash_account_code: string;
  cash_account_name: string;
  offset_account_id: string | null;
  offset_account_code: string | null;
  offset_account_name: string | null;
  journal_entry_id: string;
  created_by: string | null;
  created_at: string;
}

// Zoho Suite Milestones A-D Types
export interface ReportingTag {
  id: string;
  name: string;
  description: string;
  is_mandatory: boolean;
  is_active: boolean;
}

export interface ReportingTagValue {
  id: string;
  tag_id: string;
  code: string;
  label: string;
  is_active: boolean;
}

export interface ReportingTagWithValues {
  tag: ReportingTag;
  values: ReportingTagValue[];
}

export interface TagPnlSummaryRow {
  tag_id: string;
  tag_name: string;
  tag_value_id: string;
  code: string;
  label: string;
  revenue: string;
  expenses: string;
  net_profit: string;
}

export interface ModuleLock {
  id: string;
  module_name: string;
  lock_before_date: string;
  reason: string;
  is_locked: boolean;
  locked_at: string;
}

export interface ImportPreviewResult {
  entity_type: string;
  total_rows: number;
  ready_count: number;
  duplicate_count: number;
  invalid_count: number;
  rows: Array<{
    row_number: number;
    key: string;
    label: string;
    status: string;
    message: string | null;
  }>;
}

export interface ImportJobResult {
  id: string;
  entity_type: string;
  total_rows: number;
  imported_rows: number;
  skipped_rows: number;
  status: string;
  errors_json: string[];
  created_at: string;
}

export interface PriceList {
  id: string;
  name: string;
  currency_code: string | null;
  pricing_mode: string;
  markup_percent: string;
  is_active: boolean;
}

export interface PriceListDetail {
  price_list: PriceList;
  items: Array<{
    id: string;
    inventory_item_id: string;
    sku: string;
    item_name: string;
    custom_rate: string;
  }>;
}

export interface InventoryAdjustment {
  id: string;
  adjustment_number: string;
  adjustment_date: string;
  reason: string;
  notes: string;
  total_value_impact: string;
  status: string;
}

export interface ExpenseClaim {
  id: string;
  claim_number: string;
  employee_name: string;
  expense_date: string;
  currency_code: string;
  total_amount: string;
  is_billable: boolean;
  customer_id: string | null;
  customer_name: string | null;
  markup_percent: string;
  billed_invoice_id: string | null;
  status: string;
  notes: string;
}

export interface Project {
  id: string;
  code: string;
  name: string;
  customer_id: string;
  customer_name: string;
  billing_method: string;
  hourly_rate: string;
  budget_hours: string;
  currency_code: string;
  status: string;
}

export interface TimeEntry {
  id: string;
  project_id: string;
  task_name: string;
  staff_name: string;
  work_date: string;
  hours: string;
  hourly_rate: string;
  billable: boolean;
  billing_status: string;
  billed_invoice_id: string | null;
}

export interface ProjectProfitabilitySummary {
  project: Project;
  total_hours_logged: string;
  unbilled_hours: string;
  billed_hours: string;
  unbilled_amount: string;
  billed_amount: string;
  budget_hours_remaining: string;
}

export interface SalesOrder {
  id: string;
  so_number: string;
  customer_id: string;
  customer_name: string;
  order_date: string;
  currency_code: string;
  total_amount: string;
  status: string;
  converted_invoice_id: string | null;
}

export interface DeliveryChallan {
  id: string;
  challan_number: string;
  challan_type: string;
  customer_name: string | null;
  challan_date: string;
  transporter_name: string;
  vehicle_number: string;
  eway_bill_number: string | null;
  status: string;
  converted_invoice_id: string | null;
}

export interface RetainerInvoice {
  id: string;
  retainer_number: string;
  customer_id: string;
  customer_name: string;
  issue_date: string;
  currency_code: string;
  amount: string;
  amount_collected: string;
  amount_applied: string;
  status: string;
}

export interface WorkflowRule {
  id: string;
  name: string;
  trigger_event: string;
  threshold_amount: string | null;
  overdue_days: number | null;
  action_type: string;
  is_active: boolean;
  execution_count: number;
  last_executed_at: string | null;
}

export interface WorkflowExecution {
  id: string;
  rule_id: string;
  status: string;
  matched_count: number;
  summary: string;
  executed_at: string;
}

export interface ScheduledReport {
  id: string;
  name: string;
  report_type: string;
  format: string;
  frequency: string;
  recipient_email: string;
  next_run_date: string;
  last_sent_at: string | null;
}

export interface PortalTokenRecord {
  id: string;
  portal_type: "customer" | "vendor";
  party_name: string;
  label: string;
  expires_at: string;
  is_revoked: boolean;
}

export interface CreatePortalTokenResponse {
  record: PortalTokenRecord;
  portal_token: string;
}

export interface TdsDeduction {
  id: string;
  deduction_number: string;
  section_code: string;
  supplier_name: string;
  deduction_date: string;
  gross_amount: string;
  tds_rate: string;
  tds_amount: string;
  net_payable: string;
  challan_number: string | null;
  status: string;
}

export interface Gstr2bReconciliation {
  id: string;
  return_period: string;
  total_entries: number;
  matched_count: number;
  mismatch_count: number;
  missing_in_books_count: number;
  eligible_itc_total: string;
  created_at: string;
}

export interface IndiaEInvoiceRecord {
  id: string;
  document_type: "einvoice" | "eway_bill";
  irn: string | null;
  ack_number: string | null;
  eway_bill_number: string | null;
  signed_qr_payload: string | null;
  status: string;
  created_at: string;
}

export interface TaxSummary {
  output_tax_total: string;
  input_tax_total: string;
  net_tax_payable: string;
  active_codes_count: number;
  filed_returns_count: number;
}

export interface PayrollSummary {
  active_employees_count: number;
  total_monthly_base_salary: string;
  total_net_runs: string;
  paid_runs_count: number;
}

export interface FixedAssetsSummary {
  total_assets_count: number;
  active_assets_count: number;
  total_purchase_cost: string;
  total_accumulated_depreciation: string;
  total_net_book_value: string;
}

export interface AiModelOption {
  id: string;
  label: string;
  recommended_for: string;
}

export interface AiStarterPrompt {
  title: string;
  prompt: string;
  tag: string;
}

export interface AiChatConfigView {
  organization_id: string;
  assistant_ready: boolean;
  default_model: string;
  temperature: string;
  max_tokens: number;
  allow_tool_execution: boolean;
  custom_system_prompt: string | null;
  available_models: AiModelOption[];
  starter_prompts: AiStarterPrompt[];
  updated_at: string | null;
}

export interface AiChatSession {
  id: string;
  tenant_id: string;
  organization_id: string;
  user_id: string;
  title: string;
  model: string;
  created_at: string;
  updated_at: string;
}

export interface AiActionSummary {
  action: string;
  success: boolean;
}

export interface ChatAttachmentUpload {
  file_name: string;
  mime_type?: string;
  content_base64: string;
  category?: string;
}

export interface AiChatAttachment {
  document_id: string;
  file_name: string;
  mime_type: string;
  file_size: number;
  ocr_status: string;
  supplier_name?: string | null;
  invoice_number?: string | null;
  currency_code?: string | null;
  total_amount?: string | null;
  linked_bill_id?: string | null;
  duplicate_bill_id?: string | null;
}

export interface AiChatMessage {
  id: string;
  session_id: string;
  role: "user" | "assistant" | string;
  content: string;
  spoken_summary?: string | null;
  actions_summary: AiActionSummary[];
  attachments?: AiChatAttachment[];
  model: string | null;
  created_at: string;
}

export interface AiChatSessionDetail {
  session: AiChatSession;
  messages: AiChatMessage[];
}

export interface SendAiChatResponse {
  session: AiChatSession;
  user_message: AiChatMessage;
  assistant_message: AiChatMessage;
  actions_summary: AiActionSummary[];
  mutations_performed: boolean;
  model: string;
}
