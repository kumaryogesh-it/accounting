import type {
  Account,
  AccountBalance,
  AccountingPeriod,
  AccountingSummary,
  AgingReport,
  AiChatConfigView,
  AiChatSession,
  AiChatSessionDetail,
  ApplyBankRulesResult,
  AuditLog,
  AuditProvenanceChain,
  AuditWorkbenchReport,
  AuditWorkpaper,
  AuthResponse,
  BalanceSheetReport,
  BankAccount,
  BankReconciliation,
  BankRule,
  BankTransaction,
  BankTransactionImportResult,
  Bill,
  BillDetail,
  Budget,
  BudgetDetail,
  BudgetVsActualReport,
  CalculateTaxResponse,
  CashFlowForecastReport,
  CashFlowReport,
  ConnectionHealth,
  ConvertCurrencyResponse,
  CountryTaxRegimeInfo,
  CreateMcpTokenResponse,
  CreatePortalTokenResponse,
  CreditNote,
  CreditNoteDetail,
  Currency,
  CurrencyRevaluation,
  Customer,
  DebitNote,
  DebitNoteDetail,
  DeliveryChallan,
  DocumentDetail,
  DocumentRecord,
  Employee,
  ErrorLog,
  ExchangeRate,
  ExpenseClaim,
  FixedAsset,
  FixedAssetDetail,
  FixedAssetsSummary,
  GeneralLedgerEntry,
  Gstr2bReconciliation,
  IndiaEInvoiceRecord,
  IntegrationDetail,
  IntegrationMapping,
  IntegrationRecord,
  IntegrationSyncJob,
  InventoryAdjustment,
  InventoryItem,
  InventoryMovement,
  InventoryValuationSummary,
  Invoice,
  InvoiceDetail,
  JournalEntry,
  JournalEntryDetail,
  LedgerActivityReport,
  McpTokenRecord,
  MeResponse,
  ModuleLock,
  Organization,
  OrganizationDetail,
  OrganizationSettings,
  OrganizationTaxProfile,
  PaginatedResponse,
  PartyStatement,
  PaymentVoucher,
  PayrollRun,
  PayrollRunDetail,
  PayrollSummary,
  Permission,
  PortalTokenRecord,
  PriceListDetail,
  ProfitAndLossReport,
  Project,
  ProjectProfitabilitySummary,
  ProviderCatalogEntry,
  PurchaseOrder,
  PurchaseOrderDetail,
  Quote,
  QuoteDetail,
  ReconciliationDetail,
  RemoteReadResponse,
  RemoteWriteResponse,
  ReportingTagWithValues,
  ResolvedExchangeRate,
  RetainerInvoice,
  RoleWithPermissions,
  RecurringTemplate,
  RecurringTemplateLine,
  RunDepreciationResult,
  RunDueTemplatesResult,
  SalesOrder,
  ScheduledReport,
  Supplier,
  TagPnlSummaryRow,
  TaxCode,
  TaxCodeDetail,
  TaxCodeWithRate,
  TaxReturn,
  TaxSummary,
  TdsDeduction,
  Tenant,
  TenantMember,
  TimeEntry,
  TrialBalanceReport,
  UserProfile,
  WorkflowExecution,
  WorkflowRule,
  ImportJobResult,
  ImportPreviewResult,
  SendAiChatResponse,
} from "../types/api";

const API_BASE = import.meta.env.VITE_API_BASE_URL ?? "";
const ACCESS_TOKEN_KEY = "accounting_access_token";
const REFRESH_TOKEN_KEY = "accounting_refresh_token";
export const AUTH_CLEARED_EVENT = "accounting:auth-cleared";

let inFlightRefresh: Promise<string | null> | null = null;

function notifyAuthCleared(): void {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent(AUTH_CLEARED_EVENT));
  }
}

export function getStoredAccessToken(): string | null {
  return localStorage.getItem(ACCESS_TOKEN_KEY);
}

export function setStoredTokens(accessToken: string, refreshToken: string): void {
  localStorage.setItem(ACCESS_TOKEN_KEY, accessToken);
  localStorage.setItem(REFRESH_TOKEN_KEY, refreshToken);
}

export function clearStoredTokens(): void {
  localStorage.removeItem(ACCESS_TOKEN_KEY);
  localStorage.removeItem(REFRESH_TOKEN_KEY);
}

function isAuthLifecyclePath(path: string): boolean {
  return (
    path.startsWith("/api/v1/auth/login") ||
    path.startsWith("/api/v1/auth/register") ||
    path.startsWith("/api/v1/auth/refresh") ||
    path.startsWith("/api/v1/auth/logout")
  );
}

async function tryRefreshAccessToken(): Promise<string | null> {
  const refreshToken = localStorage.getItem(REFRESH_TOKEN_KEY);
  if (!refreshToken) return null;
  if (!inFlightRefresh) {
    inFlightRefresh = (async () => {
      try {
        const res = await fetch(`${API_BASE}/api/v1/auth/refresh`, {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            "x-source-interface": "web",
          },
          body: JSON.stringify({ refresh_token: refreshToken }),
        });
        if (!res.ok) {
          clearStoredTokens();
          notifyAuthCleared();
          return null;
        }
        const raw = await res.text().catch(() => "");
        if (!raw) {
          clearStoredTokens();
          notifyAuthCleared();
          return null;
        }
        const data = JSON.parse(raw) as AuthResponse;
        if (data?.access_token && data?.refresh_token) {
          setStoredTokens(data.access_token, data.refresh_token);
          return data.access_token;
        }
        clearStoredTokens();
        notifyAuthCleared();
        return null;
      } catch {
        return null;
      } finally {
        inFlightRefresh = null;
      }
    })();
  }
  return inFlightRefresh;
}

export class ApiError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

export function reportClientError(payload: {
  severity?: "warn" | "error" | "critical";
  source?: "frontend" | "proxy";
  error_code: string;
  http_status?: number;
  method?: string;
  path?: string;
  message: string;
  details?: Record<string, unknown>;
}): void {
  const token = getStoredAccessToken();
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    "x-source-interface": "web",
  };
  if (token) {
    headers["Authorization"] = `Bearer ${token}`;
  }
  fetch(`${API_BASE}/api/v1/error-logs/client`, {
    method: "POST",
    headers,
    body: JSON.stringify(payload),
  }).catch(() => undefined);
}

async function fetchWithAuth(
  path: string,
  init: RequestInit = {},
  retryOn401 = true
): Promise<Response> {
  const token = getStoredAccessToken();
  const headers = new Headers(init.headers);
  headers.set("x-source-interface", "web");
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }
  const res = await fetch(`${API_BASE}${path}`, { ...init, headers });
  if (res.status === 401 && !isAuthLifecyclePath(path)) {
    if (retryOn401 && localStorage.getItem(REFRESH_TOKEN_KEY)) {
      const freshAccessToken = await tryRefreshAccessToken();
      if (freshAccessToken) {
        return fetchWithAuth(path, init, false);
      }
    } else {
      clearStoredTokens();
      notifyAuthCleared();
    }
  }
  return res;
}

async function downloadFile(path: string, fallbackFilename: string): Promise<void> {
  const res = await fetchWithAuth(path);
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `Download failed with status ${res.status}`);
  }
  const blob = await res.blob();
  const disposition = res.headers.get("content-disposition") ?? "";
  const match = /filename="?([^";]+)"?/i.exec(disposition);
  const filename = match?.[1] ?? fallbackFilename;
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

async function request<T>(
  path: string,
  init: RequestInit = {},
  retryOn401 = true
): Promise<T> {
  const headers = new Headers(init.headers);
  headers.set("Content-Type", "application/json");

  let res: Response;
  try {
    res = await fetchWithAuth(path, { ...init, headers }, retryOn401);
  } catch (networkErr) {
    const message =
      networkErr instanceof Error ? networkErr.message : "Network connection failed";
    if (!path.startsWith("/api/v1/error-logs/client")) {
      reportClientError({
        severity: "error",
        source: "frontend",
        error_code: "NETWORK_ERROR",
        method: init.method ?? "GET",
        path,
        message,
      });
    }
    throw new ApiError(0, "NETWORK_ERROR", message);
  }

  if (res.status === 204) {
    return undefined as T;
  }

  const rawText = await res.text().catch(() => "");
  let data: { error?: { code?: string; message?: string } } | null = null;
  if (rawText) {
    try {
      data = JSON.parse(rawText);
    } catch {
      data = null;
    }
  }

  if (!res.ok) {
    const code = data?.error?.code ?? `HTTP_${res.status}`;
    const message =
      data?.error?.message ??
      (rawText && rawText.length < 300 ? rawText : `Request failed (${res.status})`);
    if (res.status >= 500 && !path.startsWith("/api/v1/error-logs/client")) {
      reportClientError({
        severity: "error",
        source: data ? "frontend" : "proxy",
        error_code: code,
        http_status: res.status,
        method: init.method ?? "GET",
        path,
        message,
        details: { rawText: rawText.slice(0, 500) },
      });
    }
    throw new ApiError(res.status, code, message);
  }

  return (data ?? null) as T;
}

export const api = {
  register: (body: {
    email: string;
    password: string;
    full_name: string;
    tenant_name: string;
  }) =>
    request<AuthResponse>("/api/v1/auth/register", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  login: (body: { email: string; password: string; tenant_id?: string }) =>
    request<AuthResponse>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  switchTenant: (tenant_id: string) => {
    const refresh_token = localStorage.getItem(REFRESH_TOKEN_KEY);
    if (!refresh_token) {
      return Promise.reject(new ApiError(401, "UNAUTHORIZED", "No active session refresh token"));
    }
    return request<AuthResponse>("/api/v1/auth/refresh", {
      method: "POST",
      body: JSON.stringify({ refresh_token, tenant_id }),
    });
  },

  logout: (refreshTokenOverride?: string | null) => {
    const refresh_token = refreshTokenOverride ?? localStorage.getItem(REFRESH_TOKEN_KEY);
    if (!refresh_token) return Promise.resolve();
    return request<void>("/api/v1/auth/logout", {
      method: "POST",
      keepalive: true,
      body: JSON.stringify({ refresh_token }),
    });
  },

  me: () => request<MeResponse>("/api/v1/auth/me"),
  updateUserPreferences: (body: { preferred_language: string }) =>
    request<UserProfile>("/api/v1/auth/me/preferences", {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  getTenant: () => request<Tenant>("/api/v1/tenants/current"),
  updateTenant: (body: { name?: string }) =>
    request<Tenant>("/api/v1/tenants/current", {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  listMembers: () => request<TenantMember[]>("/api/v1/tenants/current/users"),
  addMember: (body: {
    email: string;
    full_name?: string;
    password?: string;
    role_slug: string;
  }) =>
    request<TenantMember>("/api/v1/tenants/current/users", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listOrganizations: (params?: {
    status?: string;
    search?: string;
    page?: number;
    per_page?: number;
  }) => {
    const qs = new URLSearchParams();
    if (params?.status) qs.set("status", params.status);
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    if (params?.per_page) qs.set("per_page", String(params.per_page));
    const query = qs.toString();
    return request<PaginatedResponse<Organization>>(
      `/api/v1/organizations${query ? `?${query}` : ""}`
    );
  },

  listAllOrganizations: async (params?: { status?: string; search?: string }) => {
    const first = await api.listOrganizations({ ...params, page: 1, per_page: 100 });
    if (first.total <= first.items.length || first.items.length === 0) {
      return first;
    }
    const totalPages = Math.ceil(first.total / Math.max(first.per_page || 100, 1));
    const items = [...first.items];
    for (let page = 2; page <= totalPages; page += 1) {
      const next = await api.listOrganizations({ ...params, page, per_page: 100 });
      items.push(...next.items);
      if (next.items.length === 0) break;
    }
    return {
      ...first,
      items,
      per_page: items.length || first.per_page,
    };
  },

  createOrganization: (body: {
    name: string;
    code: string;
    legal_name: string;
    tax_id?: string;
    country_code: string;
    functional_currency: string;
    accounting_basis?: string;
    accounting_framework?: string;
    fiscal_year_start_month?: number;
    coa_template?: string;
    generate_fiscal_year?: number;
  }) =>
    request<OrganizationDetail>("/api/v1/organizations", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  getOrganization: (id: string) =>
    request<OrganizationDetail>(`/api/v1/organizations/${id}`),

  updateOrganization: (
    id: string,
    body: {
      name?: string;
      legal_name?: string;
      tax_id?: string;
      country_code?: string;
      functional_currency?: string;
    }
  ) =>
    request<Organization>(`/api/v1/organizations/${id}`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  archiveOrganization: (id: string) =>
    request<Organization>(`/api/v1/organizations/${id}/archive`, {
      method: "POST",
    }),

  updateOrganizationSettings: (
    id: string,
    body: {
      default_language?: string;
      timezone?: string;
      date_format?: string;
      number_format?: string;
      reporting_currency?: string;
      fiscal_year_start_month?: number;
      accounting_basis?: string;
      accounting_framework?: string;
      require_journal_approval?: boolean;
    }
  ) =>
    request<OrganizationSettings>(`/api/v1/organizations/${id}/settings`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  listCurrencies: () => request<Currency[]>("/api/v1/currencies"),
  listRoles: () => request<RoleWithPermissions[]>("/api/v1/rbac/roles"),
  listPermissions: () => request<Permission[]>("/api/v1/rbac/permissions"),

  listMcpTokens: () => request<McpTokenRecord[]>("/api/v1/mcp-tokens"),
  createMcpToken: (body: {
    name: string;
    scopes: string[];
    allowed_organization_ids?: string[];
    is_service_account: boolean;
    expires_in_days?: number;
  }) =>
    request<CreateMcpTokenResponse>("/api/v1/mcp-tokens", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  revokeMcpToken: (id: string) =>
    request<void>(`/api/v1/mcp-tokens/${id}/revoke`, { method: "POST" }),

  listAuditLogs: (params?: {
    organization_id?: string;
    source_interface?: string;
    resource_type?: string;
    search?: string;
    page?: number;
  }) => {
    const qs = new URLSearchParams();
    if (params?.organization_id) qs.set("organization_id", params.organization_id);
    if (params?.source_interface) qs.set("source_interface", params.source_interface);
    if (params?.resource_type) qs.set("resource_type", params.resource_type);
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    const query = qs.toString();
    return request<PaginatedResponse<AuditLog>>(
      `/api/v1/audit-logs${query ? `?${query}` : ""}`
    );
  },

  getAuditWorkbench: (orgId: string) =>
    request<AuditWorkbenchReport>(`/api/v1/organizations/${orgId}/audit/workbench`),

  listAuditWorkpapers: (orgId: string) =>
    request<AuditWorkpaper[]>(`/api/v1/organizations/${orgId}/audit/workpapers`),

  upsertAuditWorkpaper: (
    orgId: string,
    body: {
      finding_key: string;
      category: string;
      severity: string;
      status: string;
      title: string;
      resource_type?: string | null;
      resource_id?: string | null;
      auditor_notes: string;
    }
  ) =>
    request<AuditWorkpaper>(`/api/v1/organizations/${orgId}/audit/workpapers`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  traceAuditProvenance: (orgId: string, resourceType: string, resourceId: string) =>
    request<AuditProvenanceChain>(
      `/api/v1/organizations/${orgId}/audit/provenance?resource_type=${encodeURIComponent(
        resourceType
      )}&resource_id=${encodeURIComponent(resourceId)}`
    ),

  downloadAuditPack: (
    orgId: string,
    format: "pdf" | "xlsx" | "csv" | "json"
  ): Promise<void> =>
    downloadFile(
      `/api/v1/organizations/${orgId}/audit/export?format=${format}`,
      `audit-pack.${format}`
    ),

  listErrorLogs: (params?: {
    severity?: string;
    source?: string;
    resolved?: boolean;
    search?: string;
    page?: number;
  }) => {
    const qs = new URLSearchParams();
    if (params?.severity) qs.set("severity", params.severity);
    if (params?.source) qs.set("source", params.source);
    if (params?.resolved !== undefined) qs.set("resolved", String(params.resolved));
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    const query = qs.toString();
    return request<PaginatedResponse<ErrorLog>>(
      `/api/v1/error-logs${query ? `?${query}` : ""}`
    );
  },

  resolveErrorLog: (id: string) =>
    request<ErrorLog>(`/api/v1/error-logs/${id}/resolve`, { method: "POST" }),

  // Phase 2: Chart of Accounts
  listAccounts: (
    orgId: string,
    params?: { account_type?: string; is_active?: boolean; search?: string; per_page?: number }
  ) => {
    const qs = new URLSearchParams();
    if (params?.account_type) qs.set("account_type", params.account_type);
    if (params?.is_active !== undefined) qs.set("is_active", String(params.is_active));
    if (params?.search) qs.set("search", params.search);
    qs.set("per_page", String(params?.per_page ?? 100));
    return request<PaginatedResponse<Account>>(
      `/api/v1/organizations/${orgId}/accounts?${qs.toString()}`
    );
  },

  createAccount: (
    orgId: string,
    body: {
      code: string;
      name: string;
      account_type: string;
      parent_id?: string;
      description?: string;
      opening_balance?: string;
    }
  ) =>
    request<Account>(`/api/v1/organizations/${orgId}/accounts`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  applyAccountTemplate: (orgId: string, template: "ifrs_standard" | "us_gaap_standard") =>
    request<Account[]>(`/api/v1/organizations/${orgId}/accounts/template`, {
      method: "POST",
      body: JSON.stringify({ template }),
    }),

  archiveAccount: (orgId: string, accountId: string) =>
    request<Account>(`/api/v1/organizations/${orgId}/accounts/${accountId}/archive`, {
      method: "POST",
    }),

  getAccountBalance: (orgId: string, accountId: string) =>
    request<AccountBalance>(`/api/v1/organizations/${orgId}/accounts/${accountId}/balance`),

  // Phase 2: Accounting Periods
  listPeriods: (orgId: string, params?: { fiscal_year?: number; status?: string }) => {
    const qs = new URLSearchParams();
    if (params?.fiscal_year) qs.set("fiscal_year", String(params.fiscal_year));
    if (params?.status) qs.set("status", params.status);
    const q = qs.toString();
    return request<AccountingPeriod[]>(
      `/api/v1/organizations/${orgId}/periods${q ? `?${q}` : ""}`
    );
  },

  generateFiscalYear: (orgId: string, fiscal_year: number) =>
    request<AccountingPeriod[]>(
      `/api/v1/organizations/${orgId}/periods/generate-fiscal-year`,
      { method: "POST", body: JSON.stringify({ fiscal_year }) }
    ),

  lockPeriod: (orgId: string, periodId: string) =>
    request<AccountingPeriod>(`/api/v1/organizations/${orgId}/periods/${periodId}/lock`, {
      method: "POST",
    }),

  closePeriod: (orgId: string, periodId: string) =>
    request<AccountingPeriod>(`/api/v1/organizations/${orgId}/periods/${periodId}/close`, {
      method: "POST",
    }),

  reopenPeriod: (orgId: string, periodId: string) =>
    request<AccountingPeriod>(`/api/v1/organizations/${orgId}/periods/${periodId}/reopen`, {
      method: "POST",
    }),

  // Phase 2: Journal Entries
  listJournals: (
    orgId: string,
    params?: { status?: string; search?: string; page?: number }
  ) => {
    const qs = new URLSearchParams();
    if (params?.status) qs.set("status", params.status);
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    const q = qs.toString();
    return request<PaginatedResponse<JournalEntry>>(
      `/api/v1/organizations/${orgId}/journals${q ? `?${q}` : ""}`
    );
  },

  getJournal: (orgId: string, journalId: string) =>
    request<JournalEntryDetail>(`/api/v1/organizations/${orgId}/journals/${journalId}`),

  createJournal: (
    orgId: string,
    body: {
      transaction_date: string;
      posting_date?: string;
      currency_code?: string;
      exchange_rate?: string;
      reference_number?: string;
      description: string;
      lines: Array<{
        account_id: string;
        description?: string;
        debit_amount: string;
        credit_amount: string;
      }>;
    }
  ) =>
    request<JournalEntryDetail>(`/api/v1/organizations/${orgId}/journals`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  submitJournal: (orgId: string, journalId: string) =>
    request<JournalEntry>(`/api/v1/organizations/${orgId}/journals/${journalId}/submit`, {
      method: "POST",
    }),

  approveJournal: (orgId: string, journalId: string) =>
    request<JournalEntry>(`/api/v1/organizations/${orgId}/journals/${journalId}/approve`, {
      method: "POST",
    }),

  postJournal: (orgId: string, journalId: string) =>
    request<JournalEntryDetail>(`/api/v1/organizations/${orgId}/journals/${journalId}/post`, {
      method: "POST",
    }),

  reverseJournal: (
    orgId: string,
    journalId: string,
    body?: { reversal_date?: string; reason?: string }
  ) =>
    request<JournalEntryDetail>(`/api/v1/organizations/${orgId}/journals/${journalId}/reverse`, {
      method: "POST",
      body: JSON.stringify(body ?? {}),
    }),

  deleteDraftJournal: (orgId: string, journalId: string) =>
    request<void>(`/api/v1/organizations/${orgId}/journals/${journalId}`, {
      method: "DELETE",
    }),

  // Phase 2: General Ledger & Trial Balance
  listLedgerEntries: (
    orgId: string,
    params?: { account_id?: string; from_date?: string; to_date?: string; search?: string; page?: number }
  ) => {
    const qs = new URLSearchParams();
    if (params?.account_id) qs.set("account_id", params.account_id);
    if (params?.from_date) qs.set("from_date", params.from_date);
    if (params?.to_date) qs.set("to_date", params.to_date);
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    const q = qs.toString();
    return request<PaginatedResponse<GeneralLedgerEntry>>(
      `/api/v1/organizations/${orgId}/ledger${q ? `?${q}` : ""}`
    );
  },

  getTrialBalance: (orgId: string, asOfDate?: string) => {
    const qs = asOfDate ? `?as_of_date=${encodeURIComponent(asOfDate)}` : "";
    return request<TrialBalanceReport>(
      `/api/v1/organizations/${orgId}/ledger/trial-balance${qs}`
    );
  },

  getAccountingSummary: (orgId: string) =>
    request<AccountingSummary>(`/api/v1/organizations/${orgId}/ledger/summary`),

  // Phase 5: Multi-Currency & FX
  listExchangeRates: (orgId: string) =>
    request<ExchangeRate[]>(`/api/v1/organizations/${orgId}/currencies/exchange-rates`),

  setExchangeRate: (
    orgId: string,
    body: {
      from_currency: string;
      to_currency: string;
      rate: string;
      effective_date: string;
      rate_type?: string;
      source?: string;
    }
  ) =>
    request<ExchangeRate>(`/api/v1/organizations/${orgId}/currencies/exchange-rates`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  lookupExchangeRate: (
    orgId: string,
    fromCurrency: string,
    toCurrency: string,
    asOfDate?: string
  ) => {
    const qs = new URLSearchParams({
      from_currency: fromCurrency,
      to_currency: toCurrency,
    });
    if (asOfDate) qs.set("as_of_date", asOfDate);
    return request<ResolvedExchangeRate>(
      `/api/v1/organizations/${orgId}/currencies/exchange-rates/lookup?${qs.toString()}`
    );
  },

  convertCurrency: (
    orgId: string,
    body: { amount: string; from_currency: string; to_currency: string; as_of_date?: string }
  ) =>
    request<ConvertCurrencyResponse>(`/api/v1/organizations/${orgId}/currencies/convert`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listRevaluations: (orgId: string) =>
    request<CurrencyRevaluation[]>(`/api/v1/organizations/${orgId}/currencies/revaluations`),

  runRevaluation: (
    orgId: string,
    body: { foreign_currency: string; revaluation_date: string; closing_rate?: string }
  ) =>
    request<CurrencyRevaluation>(`/api/v1/organizations/${orgId}/currencies/revalue`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // Phase 4: Accounts Receivable (Customers & Invoices)
  listCustomers: (orgId: string, params?: { search?: string; is_active?: boolean }) => {
    const qs = new URLSearchParams();
    if (params?.search) qs.set("search", params.search);
    if (params?.is_active !== undefined) qs.set("is_active", String(params.is_active));
    qs.set("per_page", "100");
    return request<PaginatedResponse<Customer>>(
      `/api/v1/organizations/${orgId}/customers?${qs.toString()}`
    );
  },

  createCustomer: (
    orgId: string,
    body: {
      code: string;
      name: string;
      email?: string;
      tax_id?: string;
      currency_code?: string;
      payment_terms_days?: number;
      billing_address?: string;
    }
  ) =>
    request<Customer>(`/api/v1/organizations/${orgId}/customers`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listInvoices: (orgId: string, params?: { status?: string; customer_id?: string }) => {
    const qs = new URLSearchParams();
    if (params?.status) qs.set("status", params.status);
    if (params?.customer_id) qs.set("customer_id", params.customer_id);
    return request<PaginatedResponse<Invoice>>(
      `/api/v1/organizations/${orgId}/invoices${qs.toString() ? `?${qs.toString()}` : ""}`
    );
  },

  createInvoice: (
    orgId: string,
    body: {
      customer_id: string;
      issue_date: string;
      due_date?: string;
      currency_code?: string;
      exchange_rate?: string;
      reference_number?: string;
      notes?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        inventory_item_id?: string;
        revenue_account_id: string;
      }>;
    }
  ) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  downloadInvoicePdf: (
    orgId: string,
    invoiceId: string,
    invoiceNumber: string
  ): Promise<void> =>
    downloadFile(
      `/api/v1/organizations/${orgId}/invoices/${invoiceId}/pdf`,
      `${invoiceNumber}.pdf`
    ),

  getInvoice: (orgId: string, invoiceId: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices/${invoiceId}`),

  approveInvoice: (orgId: string, invoiceId: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices/${invoiceId}/approve`, {
      method: "POST",
    }),

  sendInvoice: (orgId: string, invoiceId: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices/${invoiceId}/send`, {
      method: "POST",
    }),

  recordInvoicePayment: (
    orgId: string,
    invoiceId: string,
    body: {
      payment_date: string;
      amount: string;
      cash_account_id?: string;
      payment_method?: string;
      reference?: string;
    }
  ) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices/${invoiceId}/payments`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  cancelInvoice: (orgId: string, invoiceId: string, reason?: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/invoices/${invoiceId}/cancel`, {
      method: "POST",
      body: JSON.stringify({ reason }),
    }),

  // Phase 4: Accounts Payable (Suppliers & Bills)
  listSuppliers: (orgId: string, params?: { search?: string; is_active?: boolean }) => {
    const qs = new URLSearchParams();
    if (params?.search) qs.set("search", params.search);
    if (params?.is_active !== undefined) qs.set("is_active", String(params.is_active));
    qs.set("per_page", "100");
    return request<PaginatedResponse<Supplier>>(
      `/api/v1/organizations/${orgId}/suppliers?${qs.toString()}`
    );
  },

  createSupplier: (
    orgId: string,
    body: {
      code: string;
      name: string;
      email?: string;
      tax_id?: string;
      currency_code?: string;
      payment_terms_days?: number;
      billing_address?: string;
    }
  ) =>
    request<Supplier>(`/api/v1/organizations/${orgId}/suppliers`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listBills: (orgId: string, params?: { status?: string; supplier_id?: string }) => {
    const qs = new URLSearchParams();
    if (params?.status) qs.set("status", params.status);
    if (params?.supplier_id) qs.set("supplier_id", params.supplier_id);
    return request<PaginatedResponse<Bill>>(
      `/api/v1/organizations/${orgId}/bills${qs.toString() ? `?${qs.toString()}` : ""}`
    );
  },

  createBill: (
    orgId: string,
    body: {
      supplier_id: string;
      supplier_invoice_number?: string;
      issue_date: string;
      due_date?: string;
      currency_code?: string;
      exchange_rate?: string;
      notes?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        inventory_item_id?: string;
        expense_account_id: string;
      }>;
    }
  ) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/bills`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  getBill: (orgId: string, billId: string) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/bills/${billId}`),

  approveBill: (orgId: string, billId: string) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/bills/${billId}/approve`, {
      method: "POST",
    }),

  payBill: (
    orgId: string,
    billId: string,
    body: {
      payment_date: string;
      amount: string;
      cash_account_id?: string;
      payment_method?: string;
      reference?: string;
    }
  ) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/bills/${billId}/payments`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  cancelBill: (orgId: string, billId: string, reason?: string) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/bills/${billId}/cancel`, {
      method: "POST",
      body: JSON.stringify({ reason }),
    }),

  // Phase 4: Banking & Bank Reconciliation
  listBankAccounts: (orgId: string) =>
    request<BankAccount[]>(`/api/v1/organizations/${orgId}/bank-accounts`),

  createBankAccount: (
    orgId: string,
    body: {
      account_name: string;
      account_code: string;
      bank_name: string;
      account_number_last4?: string;
      currency_code?: string;
      gl_account_id?: string;
      opening_balance?: string;
    }
  ) =>
    request<BankAccount>(`/api/v1/organizations/${orgId}/bank-accounts`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listBankTransactions: (
    orgId: string,
    bankAccountId: string,
    params?: { status?: string }
  ) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.status) qs.set("status", params.status);
    return request<PaginatedResponse<BankTransaction>>(
      `/api/v1/organizations/${orgId}/bank-accounts/${bankAccountId}/transactions?${qs.toString()}`
    );
  },

  importBankTransactions: (
    orgId: string,
    bankAccountId: string,
    body: {
      csv_content?: string;
      transactions?: Array<{
        transaction_date: string;
        description: string;
        amount: string;
        reference?: string;
      }>;
    }
  ) =>
    request<BankTransactionImportResult>(
      `/api/v1/organizations/${orgId}/bank-accounts/${bankAccountId}/transactions/import`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  listBankReconciliations: (orgId: string, bankAccountId?: string) => {
    const qs = bankAccountId ? `?bank_account_id=${encodeURIComponent(bankAccountId)}` : "";
    return request<BankReconciliation[]>(
      `/api/v1/organizations/${orgId}/bank-reconciliations${qs}`
    );
  },

  getBankReconciliation: (orgId: string, reconId: string) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}`
    ),

  startBankReconciliation: (
    orgId: string,
    body: {
      bank_account_id: string;
      statement_start_date: string;
      statement_end_date: string;
      statement_ending_balance: string;
      opening_balance?: string;
      notes?: string;
    }
  ) =>
    request<ReconciliationDetail>(`/api/v1/organizations/${orgId}/bank-reconciliations`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  autoMatchReconciliation: (orgId: string, reconId: string) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}/auto-match`,
      { method: "POST" }
    ),

  matchReconciliationItem: (
    orgId: string,
    reconId: string,
    body: { bank_transaction_id: string; journal_line_id: string; amount?: string }
  ) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}/match`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  unmatchReconciliationItem: (orgId: string, reconId: string, matchId: string) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}/matches/${matchId}`,
      { method: "DELETE" }
    ),

  recordBankAdjustment: (
    orgId: string,
    reconId: string,
    body: {
      bank_transaction_id?: string;
      adjustment_date: string;
      amount: string;
      offset_account_id: string;
      description: string;
      reference?: string;
    }
  ) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}/adjustments`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  completeBankReconciliation: (orgId: string, reconId: string) =>
    request<ReconciliationDetail>(
      `/api/v1/organizations/${orgId}/bank-reconciliations/${reconId}/complete`,
      { method: "POST" }
    ),

  getArAging: (orgId: string, asOfDate?: string) => {
    const qs = asOfDate ? `?as_of_date=${encodeURIComponent(asOfDate)}` : "";
    return request<AgingReport>(`/api/v1/organizations/${orgId}/receivables/aging${qs}`);
  },

  getCustomerStatement: (orgId: string, customerId: string) =>
    request<PartyStatement>(
      `/api/v1/organizations/${orgId}/customers/${customerId}/statement`
    ),

  getApAging: (orgId: string, asOfDate?: string) => {
    const qs = asOfDate ? `?as_of_date=${encodeURIComponent(asOfDate)}` : "";
    return request<AgingReport>(`/api/v1/organizations/${orgId}/payables/aging${qs}`);
  },

  getSupplierStatement: (orgId: string, supplierId: string) =>
    request<PartyStatement>(
      `/api/v1/organizations/${orgId}/suppliers/${supplierId}/statement`
    ),

  getProfitAndLoss: (
    orgId: string,
    params?: {
      from_date?: string;
      to_date?: string;
      compare_from_date?: string;
      compare_to_date?: string;
      reporting_currency?: string;
    }
  ) => {
    const qs = new URLSearchParams();
    if (params?.from_date) qs.set("from_date", params.from_date);
    if (params?.to_date) qs.set("to_date", params.to_date);
    if (params?.compare_from_date) qs.set("compare_from_date", params.compare_from_date);
    if (params?.compare_to_date) qs.set("compare_to_date", params.compare_to_date);
    if (params?.reporting_currency) qs.set("reporting_currency", params.reporting_currency);
    return request<ProfitAndLossReport>(
      `/api/v1/organizations/${orgId}/reports/profit-and-loss${
        qs.toString() ? `?${qs.toString()}` : ""
      }`
    );
  },

  getBalanceSheet: (
    orgId: string,
    params?: {
      as_of_date?: string;
      comparative_as_of_date?: string;
      reporting_currency?: string;
    }
  ) => {
    const qs = new URLSearchParams();
    if (params?.as_of_date) qs.set("as_of_date", params.as_of_date);
    if (params?.comparative_as_of_date) {
      qs.set("comparative_as_of_date", params.comparative_as_of_date);
    }
    if (params?.reporting_currency) qs.set("reporting_currency", params.reporting_currency);
    return request<BalanceSheetReport>(
      `/api/v1/organizations/${orgId}/reports/balance-sheet${
        qs.toString() ? `?${qs.toString()}` : ""
      }`
    );
  },

  getCashFlow: (
    orgId: string,
    params?: {
      from_date?: string;
      to_date?: string;
      method?: string;
      reporting_currency?: string;
    }
  ) => {
    const qs = new URLSearchParams();
    if (params?.from_date) qs.set("from_date", params.from_date);
    if (params?.to_date) qs.set("to_date", params.to_date);
    if (params?.method) qs.set("method", params.method);
    if (params?.reporting_currency) qs.set("reporting_currency", params.reporting_currency);
    return request<CashFlowReport>(
      `/api/v1/organizations/${orgId}/reports/cash-flow${
        qs.toString() ? `?${qs.toString()}` : ""
      }`
    );
  },

  getLedgerActivity: (
    orgId: string,
    params?: {
      from_date?: string;
      to_date?: string;
      account_type?: string;
      search?: string;
      include_zero_activity?: boolean;
      reporting_currency?: string;
    }
  ) => {
    const qs = new URLSearchParams();
    if (params?.from_date) qs.set("from_date", params.from_date);
    if (params?.to_date) qs.set("to_date", params.to_date);
    if (params?.account_type) qs.set("account_type", params.account_type);
    if (params?.search) qs.set("search", params.search);
    if (params?.include_zero_activity !== undefined) {
      qs.set("include_zero_activity", String(params.include_zero_activity));
    }
    if (params?.reporting_currency) qs.set("reporting_currency", params.reporting_currency);
    return request<LedgerActivityReport>(
      `/api/v1/organizations/${orgId}/reports/ledger-activity${
        qs.toString() ? `?${qs.toString()}` : ""
      }`
    );
  },

  downloadReportExport: async (
    orgId: string,
    params: {
      report:
        | "profit_and_loss"
        | "balance_sheet"
        | "cash_flow"
        | "trial_balance"
        | "ledger_summary"
        | "ar_aging"
        | "ap_aging";
      format: "csv" | "xlsx" | "pdf" | "json";
      from_date?: string;
      to_date?: string;
      as_of_date?: string;
      method?: string;
      reporting_currency?: string;
    }
  ): Promise<void> => {
    const qs = new URLSearchParams();
    qs.set("report", params.report);
    qs.set("format", params.format);
    if (params.from_date) qs.set("from_date", params.from_date);
    if (params.to_date) qs.set("to_date", params.to_date);
    if (params.as_of_date) qs.set("as_of_date", params.as_of_date);
    if (params.method) qs.set("method", params.method);
    if (params.reporting_currency) qs.set("reporting_currency", params.reporting_currency);

    return downloadFile(
      `/api/v1/organizations/${orgId}/reports/export?${qs.toString()}`,
      `${params.report}.${params.format}`
    );
  },

  // Phase 7: External Accounting Integrations
  listIntegrationProviders: () =>
    request<ProviderCatalogEntry[]>("/api/v1/integrations/providers"),

  listIntegrations: (orgId: string) =>
    request<IntegrationRecord[]>(`/api/v1/organizations/${orgId}/integrations`),

  getIntegration: (orgId: string, integrationId: string) =>
    request<IntegrationDetail>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}`
    ),

  connectIntegration: (
    orgId: string,
    body: {
      provider: string;
      display_name?: string;
      environment?: "production" | "sandbox" | "custom";
      api_base_url?: string;
      external_realm_id?: string;
      client_id?: string;
      client_secret?: string;
      access_token?: string;
      refresh_token?: string;
      ai_read_enabled?: boolean;
      ai_write_enabled?: boolean;
    }
  ) =>
    request<IntegrationDetail>(`/api/v1/organizations/${orgId}/integrations`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  disconnectIntegration: (orgId: string, integrationId: string) =>
    request<IntegrationRecord>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/disconnect`,
      { method: "POST" }
    ),

  updateIntegrationAiPermissions: (
    orgId: string,
    integrationId: string,
    body: { ai_read_enabled: boolean; ai_write_enabled: boolean }
  ) =>
    request<IntegrationRecord>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/ai-permissions`,
      {
        method: "PATCH",
        body: JSON.stringify(body),
      }
    ),

  buildIntegrationAuthorizeUrl: (
    orgId: string,
    integrationId: string,
    body: { redirect_uri: string; scopes?: string[]; use_pkce?: boolean }
  ) =>
    request<{
      integration_id: string;
      provider: string;
      authorize_url: string;
      state: string;
      pkce_enabled: boolean;
    }>(`/api/v1/organizations/${orgId}/integrations/${integrationId}/oauth/authorize-url`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  testIntegrationConnection: (orgId: string, integrationId: string) =>
    request<ConnectionHealth>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/test`,
      { method: "POST" }
    ),

  readRemoteIntegrationData: (
    orgId: string,
    integrationId: string,
    entityType: "accounts" | "customers" | "suppliers" | "invoices" | "bills" | "journals",
    limit = 50
  ) =>
    request<RemoteReadResponse>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/remote?entity_type=${encodeURIComponent(
        entityType
      )}&limit=${limit}`
    ),

  writeRemoteIntegrationData: (
    orgId: string,
    integrationId: string,
    body: {
      entity_type: "account" | "invoice" | "bill" | "journal";
      local_entity_id?: string;
      account?: { code: string; name: string; account_type: string; description?: string };
      invoice?: {
        customer_external_id: string;
        invoice_number?: string;
        issue_date: string;
        due_date?: string;
        currency_code?: string;
        lines: Array<{
          description: string;
          quantity: string;
          unit_price: string;
          account_code_or_id?: string;
        }>;
      };
      bill?: {
        supplier_external_id: string;
        bill_number?: string;
        issue_date: string;
        due_date?: string;
        currency_code?: string;
        lines: Array<{
          description: string;
          quantity: string;
          unit_price: string;
          account_code_or_id?: string;
        }>;
      };
      journal?: {
        entry_date: string;
        reference?: string;
        narration: string;
        currency_code?: string;
        lines: Array<{
          account_code_or_id: string;
          description: string;
          debit_amount: string;
          credit_amount: string;
        }>;
      };
    }
  ) =>
    request<RemoteWriteResponse>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/remote`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  runIntegrationSync: (
    orgId: string,
    integrationId: string,
    body: {
      direction: "import" | "export" | "bidirectional";
      entity_types?: string[];
      limit?: number;
    }
  ) =>
    request<IntegrationSyncJob>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/sync`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  listIntegrationMappings: (orgId: string, integrationId: string) =>
    request<IntegrationMapping[]>(
      `/api/v1/organizations/${orgId}/integrations/${integrationId}/mappings`
    ),

  // Inventory
  listInventoryItems: (orgId: string, params?: { search?: string; active_only?: boolean }) => {
    const qs = new URLSearchParams();
    if (params?.search) qs.set("search", params.search);
    if (params?.active_only !== undefined) qs.set("active_only", String(params.active_only));
    return request<InventoryItem[]>(
      `/api/v1/organizations/${orgId}/inventory/items${qs.toString() ? `?${qs.toString()}` : ""}`
    );
  },

  getInventoryValuation: (orgId: string) =>
    request<InventoryValuationSummary>(`/api/v1/organizations/${orgId}/inventory/valuation`),

  createInventoryItem: (
    orgId: string,
    body: {
      sku: string;
      name: string;
      description?: string;
      unit_of_measure?: string;
      valuation_method?: string;
      sale_price?: string;
      reorder_point?: string;
      inventory_account_id?: string;
      cogs_account_id?: string;
    }
  ) =>
    request<InventoryItem>(`/api/v1/organizations/${orgId}/inventory/items`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listInventoryMovements: (orgId: string, itemId?: string) => {
    const qs = itemId ? `?item_id=${encodeURIComponent(itemId)}` : "";
    return request<InventoryMovement[]>(
      `/api/v1/organizations/${orgId}/inventory/movements${qs}`
    );
  },

  recordInventoryMovement: (
    orgId: string,
    itemId: string,
    body: {
      movement_type: string;
      movement_date: string;
      quantity: string;
      unit_cost?: string;
      reference?: string;
      notes?: string;
      offset_account_id?: string;
    }
  ) =>
    request<InventoryMovement>(
      `/api/v1/organizations/${orgId}/inventory/items/${itemId}/movements`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  // Payroll
  listEmployees: (orgId: string, status?: string) => {
    const qs = status ? `?status=${encodeURIComponent(status)}` : "";
    return request<Employee[]>(`/api/v1/organizations/${orgId}/payroll/employees${qs}`);
  },

  createEmployee: (
    orgId: string,
    body: {
      employee_code: string;
      full_name: string;
      email?: string;
      department?: string;
      job_title?: string;
      pay_frequency?: string;
      currency_code?: string;
      base_salary: string;
      tax_rate_percent?: string;
      deduction_amount?: string;
      employer_tax_rate_percent?: string;
      expense_account_id?: string;
      hired_at?: string;
    }
  ) =>
    request<Employee>(`/api/v1/organizations/${orgId}/payroll/employees`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  updateEmployee: (
    orgId: string,
    employeeId: string,
    body: {
      full_name?: string;
      email?: string;
      department?: string;
      job_title?: string;
      pay_frequency?: string;
      base_salary?: string;
      tax_rate_percent?: string;
      deduction_amount?: string;
      employer_tax_rate_percent?: string;
      status?: string;
    }
  ) =>
    request<Employee>(`/api/v1/organizations/${orgId}/payroll/employees/${employeeId}`, {
      method: "PUT",
      body: JSON.stringify(body),
    }),

  listPayrollRuns: (orgId: string) =>
    request<PayrollRun[]>(`/api/v1/organizations/${orgId}/payroll/runs`),

  getPayrollSummary: (orgId: string) =>
    request<PayrollSummary>(`/api/v1/organizations/${orgId}/payroll/summary`),

  getPayrollRun: (orgId: string, runId: string) =>
    request<PayrollRunDetail>(`/api/v1/organizations/${orgId}/payroll/runs/${runId}`),

  createPayrollRun: (
    orgId: string,
    body: {
      period_start: string;
      period_end: string;
      pay_date: string;
      pay_frequency?: string;
      notes?: string;
      expense_account_id?: string;
      payable_account_id?: string;
      tax_liability_account_id?: string;
    }
  ) =>
    request<PayrollRunDetail>(`/api/v1/organizations/${orgId}/payroll/runs`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  approvePayrollRun: (orgId: string, runId: string) =>
    request<PayrollRunDetail>(
      `/api/v1/organizations/${orgId}/payroll/runs/${runId}/approve`,
      { method: "POST" }
    ),

  payPayrollRun: (
    orgId: string,
    runId: string,
    body: { cash_account_id?: string; payment_date?: string }
  ) =>
    request<PayrollRunDetail>(`/api/v1/organizations/${orgId}/payroll/runs/${runId}/pay`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  cancelPayrollRun: (orgId: string, runId: string) =>
    request<PayrollRunDetail>(
      `/api/v1/organizations/${orgId}/payroll/runs/${runId}/cancel`,
      { method: "POST" }
    ),

  // GST / VAT & Country Taxation
  listTaxRegimes: () => request<CountryTaxRegimeInfo[]>("/api/v1/tax/regimes"),

  getOrgTaxProfile: (orgId: string) =>
    request<OrganizationTaxProfile>(`/api/v1/organizations/${orgId}/tax/profile`),

  getTaxSummary: (orgId: string) =>
    request<TaxSummary>(`/api/v1/organizations/${orgId}/tax/summary`),

  listTaxCodes: (orgId: string, params?: { country_code?: string; active_only?: boolean }) => {
    const qs = new URLSearchParams();
    if (params?.country_code) qs.set("country_code", params.country_code);
    if (params?.active_only !== undefined) qs.set("active_only", String(params.active_only));
    return request<TaxCodeWithRate[]>(
      `/api/v1/organizations/${orgId}/tax/codes${qs.toString() ? `?${qs.toString()}` : ""}`
    );
  },

  getTaxCode: (orgId: string, taxId: string) =>
    request<TaxCodeDetail>(`/api/v1/organizations/${orgId}/tax/codes/${taxId}`),

  createTaxCode: (
    orgId: string,
    body: {
      code: string;
      name: string;
      tax_type: string;
      country_code?: string;
      applies_to?: string;
      is_reverse_charge?: boolean;
      hsn_sac_category?: string;
      description?: string;
      rate: string;
      effective_from?: string;
    }
  ) =>
    request<TaxCodeDetail>(`/api/v1/organizations/${orgId}/tax/codes`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  addTaxRateVersion: (
    orgId: string,
    taxId: string,
    body: { rate: string; effective_from: string; notes?: string }
  ) =>
    request<TaxCodeDetail>(`/api/v1/organizations/${orgId}/tax/codes/${taxId}/rates`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  bootstrapCountryTaxes: (orgId: string, countryCode?: string) =>
    request<TaxCode[]>(`/api/v1/organizations/${orgId}/tax/bootstrap`, {
      method: "POST",
      body: JSON.stringify({ country_code: countryCode || undefined }),
    }),

  calculateTax: (
    orgId: string,
    body: {
      tax_code_id?: string;
      tax_code?: string;
      amount: string;
      transaction_date?: string;
      is_tax_inclusive?: boolean;
      supply_scope?: "intra_state" | "inter_state";
    }
  ) =>
    request<CalculateTaxResponse>(`/api/v1/organizations/${orgId}/tax/calculate`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listTaxReturns: (orgId: string) =>
    request<TaxReturn[]>(`/api/v1/organizations/${orgId}/tax/returns`),

  generateTaxReturn: (
    orgId: string,
    body: { period_start: string; period_end: string; notes?: string }
  ) =>
    request<TaxReturn>(`/api/v1/organizations/${orgId}/tax/returns`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  fileTaxReturn: (orgId: string, returnId: string) =>
    request<TaxReturn>(`/api/v1/organizations/${orgId}/tax/returns/${returnId}/file`, {
      method: "POST",
    }),

  settleTaxReturn: (
    orgId: string,
    returnId: string,
    body: { settlement_date?: string; tax_account_id?: string; cash_account_id?: string }
  ) =>
    request<TaxReturn>(`/api/v1/organizations/${orgId}/tax/returns/${returnId}/settle`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // Commercial: Quotes, Purchase Orders, Credit Notes
  listQuotes: (orgId: string, params?: { status?: string; customer_id?: string }) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.status) qs.set("status", params.status);
    if (params?.customer_id) qs.set("customer_id", params.customer_id);
    return request<PaginatedResponse<Quote>>(
      `/api/v1/organizations/${orgId}/quotes?${qs.toString()}`
    );
  },

  getQuote: (orgId: string, quoteId: string) =>
    request<QuoteDetail>(`/api/v1/organizations/${orgId}/quotes/${quoteId}`),

  createQuote: (
    orgId: string,
    body: {
      customer_id: string;
      reference_number?: string;
      issue_date: string;
      expiry_date?: string;
      currency_code?: string;
      notes?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        revenue_account_id: string;
        inventory_item_id?: string;
      }>;
    }
  ) =>
    request<QuoteDetail>(`/api/v1/organizations/${orgId}/quotes`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  sendQuote: (orgId: string, quoteId: string) =>
    request<QuoteDetail>(`/api/v1/organizations/${orgId}/quotes/${quoteId}/send`, {
      method: "POST",
    }),

  acceptQuote: (orgId: string, quoteId: string) =>
    request<QuoteDetail>(`/api/v1/organizations/${orgId}/quotes/${quoteId}/accept`, {
      method: "POST",
    }),

  declineQuote: (orgId: string, quoteId: string) =>
    request<QuoteDetail>(`/api/v1/organizations/${orgId}/quotes/${quoteId}/decline`, {
      method: "POST",
    }),

  convertQuoteToInvoice: (orgId: string, quoteId: string, issueDate?: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/quotes/${quoteId}/convert`, {
      method: "POST",
      body: JSON.stringify({ issue_date: issueDate || undefined }),
    }),

  listPurchaseOrders: (orgId: string, params?: { status?: string; supplier_id?: string }) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.status) qs.set("status", params.status);
    if (params?.supplier_id) qs.set("supplier_id", params.supplier_id);
    return request<PaginatedResponse<PurchaseOrder>>(
      `/api/v1/organizations/${orgId}/purchase-orders?${qs.toString()}`
    );
  },

  getPurchaseOrder: (orgId: string, poId: string) =>
    request<PurchaseOrderDetail>(`/api/v1/organizations/${orgId}/purchase-orders/${poId}`),

  createPurchaseOrder: (
    orgId: string,
    body: {
      supplier_id: string;
      reference_number?: string;
      issue_date: string;
      expected_date?: string;
      currency_code?: string;
      notes?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        expense_account_id: string;
        inventory_item_id?: string;
      }>;
    }
  ) =>
    request<PurchaseOrderDetail>(`/api/v1/organizations/${orgId}/purchase-orders`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  approvePurchaseOrder: (orgId: string, poId: string) =>
    request<PurchaseOrderDetail>(
      `/api/v1/organizations/${orgId}/purchase-orders/${poId}/approve`,
      { method: "POST" }
    ),

  cancelPurchaseOrder: (orgId: string, poId: string) =>
    request<PurchaseOrderDetail>(
      `/api/v1/organizations/${orgId}/purchase-orders/${poId}/cancel`,
      { method: "POST" }
    ),

  convertPoToBill: (orgId: string, poId: string, issueDate?: string) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/purchase-orders/${poId}/convert`, {
      method: "POST",
      body: JSON.stringify({ issue_date: issueDate || undefined }),
    }),

  listCreditNotes: (
    orgId: string,
    params?: { credit_type?: "sales_credit" | "vendor_credit"; status?: string }
  ) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.credit_type) qs.set("credit_type", params.credit_type);
    if (params?.status) qs.set("status", params.status);
    return request<PaginatedResponse<CreditNote>>(
      `/api/v1/organizations/${orgId}/credit-notes?${qs.toString()}`
    );
  },

  getCreditNote: (orgId: string, cnId: string) =>
    request<CreditNoteDetail>(`/api/v1/organizations/${orgId}/credit-notes/${cnId}`),

  createCreditNote: (
    orgId: string,
    body: {
      credit_type: "sales_credit" | "vendor_credit";
      customer_id?: string;
      supplier_id?: string;
      invoice_id?: string;
      bill_id?: string;
      issue_date: string;
      currency_code?: string;
      reason?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        account_id: string;
      }>;
    }
  ) =>
    request<CreditNoteDetail>(`/api/v1/organizations/${orgId}/credit-notes`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  approveCreditNote: (orgId: string, cnId: string) =>
    request<CreditNoteDetail>(`/api/v1/organizations/${orgId}/credit-notes/${cnId}/approve`, {
      method: "POST",
    }),

  applyCreditNote: (
    orgId: string,
    cnId: string,
    body: { target_id: string; amount: string; applied_date?: string }
  ) =>
    request<CreditNoteDetail>(`/api/v1/organizations/${orgId}/credit-notes/${cnId}/apply`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  voidCreditNote: (orgId: string, cnId: string) =>
    request<CreditNoteDetail>(`/api/v1/organizations/${orgId}/credit-notes/${cnId}/void`, {
      method: "POST",
    }),

  // Bank Rules & Recurring Templates
  listBankRules: (orgId: string) =>
    request<BankRule[]>(`/api/v1/organizations/${orgId}/bank-rules`),

  createBankRule: (
    orgId: string,
    body: {
      name: string;
      priority?: number;
      direction?: "any" | "inflow" | "outflow";
      match_field?: "description" | "reference" | "any";
      match_operator?: "contains" | "equals" | "starts_with";
      match_value: string;
      min_amount?: string;
      max_amount?: string;
      target_account_id: string;
      tax_code_id?: string;
      auto_create_journal?: boolean;
    }
  ) =>
    request<BankRule>(`/api/v1/organizations/${orgId}/bank-rules`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  deleteBankRule: (orgId: string, ruleId: string) =>
    request<void>(`/api/v1/organizations/${orgId}/bank-rules/${ruleId}`, {
      method: "DELETE",
    }),

  applyBankRules: (orgId: string, bankAccountId: string) =>
    request<ApplyBankRulesResult>(
      `/api/v1/organizations/${orgId}/bank-accounts/${bankAccountId}/apply-rules`,
      { method: "POST" }
    ),

  listRecurringTemplates: (orgId: string, templateType?: "invoice" | "bill") => {
    const qs = templateType ? `?template_type=${templateType}` : "";
    return request<RecurringTemplate[]>(
      `/api/v1/organizations/${orgId}/recurring-templates${qs}`
    );
  },

  createRecurringTemplate: (
    orgId: string,
    body: {
      name: string;
      template_type: "invoice" | "bill";
      customer_id?: string;
      supplier_id?: string;
      frequency: "weekly" | "biweekly" | "monthly" | "quarterly" | "yearly";
      start_date: string;
      end_date?: string;
      auto_approve?: boolean;
      currency_code?: string;
      notes?: string;
      lines: RecurringTemplateLine[];
    }
  ) =>
    request<RecurringTemplate>(`/api/v1/organizations/${orgId}/recurring-templates`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  toggleRecurringTemplate: (orgId: string, templateId: string, is_active: boolean) =>
    request<RecurringTemplate>(
      `/api/v1/organizations/${orgId}/recurring-templates/${templateId}/toggle`,
      { method: "POST", body: JSON.stringify({ is_active }) }
    ),

  deleteRecurringTemplate: (orgId: string, templateId: string) =>
    request<void>(`/api/v1/organizations/${orgId}/recurring-templates/${templateId}`, {
      method: "DELETE",
    }),

  runDueRecurringTemplates: (orgId: string, as_of_date?: string) =>
    request<RunDueTemplatesResult>(
      `/api/v1/organizations/${orgId}/recurring-templates/run-due`,
      {
        method: "POST",
        body: JSON.stringify({ as_of_date: as_of_date || undefined }),
      }
    ),

  // Fixed Assets, Budgets & Cash Flow Forecast (Milestone 4)
  listFixedAssets: (orgId: string) =>
    request<FixedAsset[]>(`/api/v1/organizations/${orgId}/fixed-assets`),

  getFixedAssetsSummary: (orgId: string) =>
    request<FixedAssetsSummary>(`/api/v1/organizations/${orgId}/fixed-assets/summary`),

  getFixedAsset: (orgId: string, assetId: string) =>
    request<FixedAssetDetail>(`/api/v1/organizations/${orgId}/fixed-assets/${assetId}`),

  registerFixedAsset: (
    orgId: string,
    body: {
      asset_code: string;
      name: string;
      category?: string;
      purchase_date: string;
      in_service_date?: string;
      purchase_cost: string;
      salvage_value?: string;
      useful_life_months: number;
      depreciation_method?: "straight_line" | "declining_balance";
      acquisition_offset_account_id?: string;
    }
  ) =>
    request<FixedAssetDetail>(`/api/v1/organizations/${orgId}/fixed-assets`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  runDepreciation: (orgId: string, depreciationDate: string) =>
    request<RunDepreciationResult>(`/api/v1/organizations/${orgId}/fixed-assets/depreciate`, {
      method: "POST",
      body: JSON.stringify({ depreciation_date: depreciationDate }),
    }),

  disposeFixedAsset: (
    orgId: string,
    assetId: string,
    body: { disposal_date: string; proceeds: string; proceeds_account_id?: string }
  ) =>
    request<FixedAssetDetail>(
      `/api/v1/organizations/${orgId}/fixed-assets/${assetId}/dispose`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  listBudgets: (orgId: string) =>
    request<Budget[]>(`/api/v1/organizations/${orgId}/budgets`),

  createBudget: (
    orgId: string,
    body: {
      name: string;
      fiscal_year: number;
      notes?: string;
      lines: Array<{ account_id: string; month_index: number; budget_amount: string }>;
    }
  ) =>
    request<BudgetDetail>(`/api/v1/organizations/${orgId}/budgets`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  getBudgetVsActual: (orgId: string, budgetId: string, throughMonth?: number) => {
    const qs = throughMonth ? `?through_month=${throughMonth}` : "";
    return request<BudgetVsActualReport>(
      `/api/v1/organizations/${orgId}/budgets/${budgetId}/vs-actual${qs}`
    );
  },

  getCashFlowForecast: (orgId: string, asOfDate?: string) => {
    const qs = asOfDate ? `?as_of_date=${asOfDate}` : "";
    return request<CashFlowForecastReport>(
      `/api/v1/organizations/${orgId}/reports/cash-flow-forecast${qs}`
    );
  },

  // Documents & OCR (Phase 6)
  listDocuments: (orgId: string, params?: { category?: string; ocr_status?: string }) => {
    const qs = new URLSearchParams();
    if (params?.category) qs.set("category", params.category);
    if (params?.ocr_status) qs.set("ocr_status", params.ocr_status);
    const suffix = qs.toString() ? `?${qs.toString()}` : "";
    return request<DocumentRecord[]>(`/api/v1/organizations/${orgId}/documents${suffix}`);
  },

  getDocument: (orgId: string, docId: string) =>
    request<DocumentDetail>(`/api/v1/organizations/${orgId}/documents/${docId}`),

  uploadDocument: (
    orgId: string,
    body: {
      file_name: string;
      mime_type?: string;
      content_base64: string;
      category?: string;
      auto_process?: boolean;
    }
  ) =>
    request<DocumentDetail>(`/api/v1/organizations/${orgId}/documents`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  processDocumentOcr: (orgId: string, docId: string) =>
    request<DocumentDetail>(`/api/v1/organizations/${orgId}/documents/${docId}/process`, {
      method: "POST",
    }),

  correctDocumentExtraction: (
    orgId: string,
    docId: string,
    body: {
      matched_supplier_id?: string | null;
      supplier_name?: string;
      supplier_tax_id?: string;
      invoice_number?: string;
      issue_date?: string;
      due_date?: string;
      currency_code?: string;
      subtotal?: string;
      tax_total?: string;
      total_amount?: string;
      line_items?: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        line_total: string;
      }>;
    }
  ) =>
    request<DocumentDetail>(`/api/v1/organizations/${orgId}/documents/${docId}/extraction`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  createBillFromDocument: (
    orgId: string,
    docId: string,
    body?: {
      supplier_id?: string;
      expense_account_id?: string;
      tax_code_id?: string;
      notes?: string;
      auto_create_supplier?: boolean;
    }
  ) =>
    request<BillDetail>(`/api/v1/organizations/${orgId}/documents/${docId}/create-bill`, {
      method: "POST",
      body: JSON.stringify(body ?? {}),
    }),

  // Debit Notes & Payment/Receipt Vouchers
  listDebitNotes: (
    orgId: string,
    params?: { debit_type?: string; status?: string }
  ) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.debit_type) qs.set("debit_type", params.debit_type);
    if (params?.status) qs.set("status", params.status);
    return request<PaginatedResponse<DebitNote>>(
      `/api/v1/organizations/${orgId}/debit-notes?${qs.toString()}`
    );
  },

  createDebitNote: (
    orgId: string,
    body: {
      debit_type: "vendor_debit" | "sales_debit";
      customer_id?: string;
      supplier_id?: string;
      invoice_id?: string;
      bill_id?: string;
      reference_number?: string;
      issue_date: string;
      currency_code?: string;
      exchange_rate?: string;
      reason?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        tax_code_id?: string;
        account_id: string;
      }>;
    }
  ) =>
    request<DebitNoteDetail>(`/api/v1/organizations/${orgId}/debit-notes`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  approveDebitNote: (orgId: string, debitNoteId: string) =>
    request<DebitNoteDetail>(
      `/api/v1/organizations/${orgId}/debit-notes/${debitNoteId}/approve`,
      { method: "POST" }
    ),

  applyDebitNote: (
    orgId: string,
    debitNoteId: string,
    body: { target_id: string; amount: string; applied_date?: string }
  ) =>
    request<DebitNoteDetail>(
      `/api/v1/organizations/${orgId}/debit-notes/${debitNoteId}/apply`,
      {
        method: "POST",
        body: JSON.stringify(body),
      }
    ),

  voidDebitNote: (orgId: string, debitNoteId: string) =>
    request<DebitNoteDetail>(
      `/api/v1/organizations/${orgId}/debit-notes/${debitNoteId}/void`,
      { method: "POST" }
    ),

  listPaymentVouchers: (
    orgId: string,
    params?: {
      payment_type?: "supplier_payment" | "customer_receipt";
      customer_id?: string;
      supplier_id?: string;
    }
  ) => {
    const qs = new URLSearchParams({ per_page: "100" });
    if (params?.payment_type) qs.set("payment_type", params.payment_type);
    if (params?.customer_id) qs.set("customer_id", params.customer_id);
    if (params?.supplier_id) qs.set("supplier_id", params.supplier_id);
    return request<PaginatedResponse<PaymentVoucher>>(
      `/api/v1/organizations/${orgId}/payments?${qs.toString()}`
    );
  },

  createPaymentVoucher: (
    orgId: string,
    body: {
      payment_type: "supplier_payment" | "customer_receipt";
      payment_date: string;
      amount: string;
      currency_code?: string;
      exchange_rate?: string;
      cash_account_id?: string;
      invoice_id?: string;
      bill_id?: string;
      customer_id?: string;
      supplier_id?: string;
      offset_account_id?: string;
      payment_method?: string;
      reference?: string;
      notes?: string;
    }
  ) =>
    request<PaymentVoucher>(`/api/v1/organizations/${orgId}/payments`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // Zoho Suite Milestones A-D
  listReportingTags: (orgId: string) =>
    request<ReportingTagWithValues[]>(`/api/v1/organizations/${orgId}/reporting-tags`),
  createReportingTag: (
    orgId: string,
    body: {
      name: string;
      description?: string;
      initial_values: Array<{ code: string; label: string }>;
    }
  ) =>
    request<ReportingTagWithValues>(`/api/v1/organizations/${orgId}/reporting-tags`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  getTagPnlSummary: (orgId: string) =>
    request<TagPnlSummaryRow[]>(`/api/v1/organizations/${orgId}/reports/tag-pnl`),

  listModuleLocks: (orgId: string) =>
    request<ModuleLock[]>(`/api/v1/organizations/${orgId}/module-locks`),
  setModuleLock: (
    orgId: string,
    body: { module_name: string; lock_before_date: string; is_locked: boolean; reason?: string }
  ) =>
    request<ModuleLock>(`/api/v1/organizations/${orgId}/module-locks`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  bulkRecategorizeAccount: (
    orgId: string,
    body: {
      from_account_id: string;
      to_account_id: string;
      posting_date: string;
      amount: string;
      description?: string;
    }
  ) =>
    request<{ journal_entry_id: string; journal_number: string }>(
      `/api/v1/organizations/${orgId}/accounts/bulk-recategorize`,
      { method: "POST", body: JSON.stringify(body) }
    ),

  previewCsvImport: (
    orgId: string,
    body: { entity_type: string; csv_content: string; posting_date?: string }
  ) =>
    request<ImportPreviewResult>(`/api/v1/organizations/${orgId}/import/preview`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  executeCsvImport: (
    orgId: string,
    body: { entity_type: string; csv_content: string; posting_date?: string }
  ) =>
    request<ImportJobResult>(`/api/v1/organizations/${orgId}/import/execute`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listPriceLists: (orgId: string) =>
    request<PriceListDetail[]>(`/api/v1/organizations/${orgId}/price-lists`),
  createPriceList: (
    orgId: string,
    body: {
      name: string;
      pricing_mode?: string;
      markup_percent?: string;
      items?: Array<{ inventory_item_id: string; custom_rate: string }>;
    }
  ) =>
    request<PriceListDetail>(`/api/v1/organizations/${orgId}/price-lists`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listInventoryAdjustments: (orgId: string) =>
    request<InventoryAdjustment[]>(`/api/v1/organizations/${orgId}/inventory/adjustments`),
  createInventoryAdjustment: (
    orgId: string,
    body: {
      adjustment_date: string;
      reason: string;
      notes?: string;
      adjustment_account_id?: string;
      lines: Array<{ inventory_item_id: string; quantity_delta: string; unit_cost?: string }>;
    }
  ) =>
    request<InventoryAdjustment>(`/api/v1/organizations/${orgId}/inventory/adjustments`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  listExpenseClaims: (orgId: string) =>
    request<ExpenseClaim[]>(`/api/v1/organizations/${orgId}/expense-claims`),
  createExpenseClaim: (
    orgId: string,
    body: {
      employee_name: string;
      expense_date: string;
      is_billable: boolean;
      customer_id?: string;
      markup_percent?: string;
      notes?: string;
      lines: Array<{
        description: string;
        category?: string;
        amount: string;
        tax_amount?: string;
        expense_account_id: string;
        tag_value_id?: string;
      }>;
    }
  ) =>
    request<ExpenseClaim>(`/api/v1/organizations/${orgId}/expense-claims`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  approveExpenseClaim: (orgId: string, claimId: string) =>
    request<ExpenseClaim>(`/api/v1/organizations/${orgId}/expense-claims/${claimId}/approve`, {
      method: "POST",
    }),
  billExpenseClaim: (orgId: string, claimId: string) =>
    request<InvoiceDetail>(
      `/api/v1/organizations/${orgId}/expense-claims/${claimId}/convert-to-invoice`,
      { method: "POST", body: JSON.stringify({}) }
    ),

  listProjects: (orgId: string) =>
    request<Project[]>(`/api/v1/organizations/${orgId}/projects`),
  createProject: (
    orgId: string,
    body: {
      code: string;
      name: string;
      customer_id: string;
      billing_method?: string;
      hourly_rate?: string;
      budget_hours?: string;
    }
  ) =>
    request<Project>(`/api/v1/organizations/${orgId}/projects`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  listTimeEntries: (orgId: string, projectId: string) =>
    request<TimeEntry[]>(`/api/v1/organizations/${orgId}/projects/${projectId}/time-entries`),
  logTimeEntry: (
    orgId: string,
    projectId: string,
    body: {
      task_name: string;
      staff_name: string;
      work_date: string;
      hours: string;
      hourly_rate?: string;
      billable?: boolean;
    }
  ) =>
    request<TimeEntry>(`/api/v1/organizations/${orgId}/projects/${projectId}/time-entries`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  getProjectProfitability: (orgId: string, projectId: string) =>
    request<ProjectProfitabilitySummary>(
      `/api/v1/organizations/${orgId}/projects/${projectId}/profitability`
    ),
  billProjectTime: (orgId: string, projectId: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/projects/${projectId}/bill-time`, {
      method: "POST",
      body: JSON.stringify({}),
    }),

  listSalesOrders: (orgId: string) =>
    request<SalesOrder[]>(`/api/v1/organizations/${orgId}/sales-orders`),
  createSalesOrder: (
    orgId: string,
    body: {
      customer_id: string;
      order_date: string;
      notes?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_price: string;
        tax_rate: string;
        revenue_account_id: string;
      }>;
    }
  ) =>
    request<SalesOrder>(`/api/v1/organizations/${orgId}/sales-orders`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  confirmSalesOrder: (orgId: string, soId: string) =>
    request<SalesOrder>(`/api/v1/organizations/${orgId}/sales-orders/${soId}/confirm`, {
      method: "POST",
    }),
  convertSalesOrder: (orgId: string, soId: string) =>
    request<InvoiceDetail>(`/api/v1/organizations/${orgId}/sales-orders/${soId}/convert`, {
      method: "POST",
      body: JSON.stringify({}),
    }),

  listDeliveryChallans: (orgId: string) =>
    request<DeliveryChallan[]>(`/api/v1/organizations/${orgId}/delivery-challans`),
  createDeliveryChallan: (
    orgId: string,
    body: {
      challan_type?: string;
      customer_id?: string;
      challan_date: string;
      transporter_name?: string;
      vehicle_number?: string;
      lines: Array<{
        description: string;
        quantity: string;
        unit_rate: string;
        revenue_account_id: string;
      }>;
    }
  ) =>
    request<DeliveryChallan>(`/api/v1/organizations/${orgId}/delivery-challans`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  dispatchDeliveryChallan: (orgId: string, challanId: string) =>
    request<DeliveryChallan>(
      `/api/v1/organizations/${orgId}/delivery-challans/${challanId}/dispatch`,
      { method: "POST" }
    ),
  convertDeliveryChallan: (orgId: string, challanId: string) =>
    request<InvoiceDetail>(
      `/api/v1/organizations/${orgId}/delivery-challans/${challanId}/convert`,
      { method: "POST", body: JSON.stringify({}) }
    ),

  listRetainers: (orgId: string) =>
    request<RetainerInvoice[]>(`/api/v1/organizations/${orgId}/retainer-invoices`),
  createRetainer: (
    orgId: string,
    body: { customer_id: string; issue_date: string; amount: string; notes?: string }
  ) =>
    request<RetainerInvoice>(`/api/v1/organizations/${orgId}/retainer-invoices`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  collectRetainer: (
    orgId: string,
    retainerId: string,
    body: { payment_date: string; amount: string }
  ) =>
    request<RetainerInvoice>(
      `/api/v1/organizations/${orgId}/retainer-invoices/${retainerId}/collect`,
      { method: "POST", body: JSON.stringify(body) }
    ),
  applyRetainer: (
    orgId: string,
    retainerId: string,
    body: { invoice_id: string; amount: string }
  ) =>
    request<RetainerInvoice>(
      `/api/v1/organizations/${orgId}/retainer-invoices/${retainerId}/apply`,
      { method: "POST", body: JSON.stringify(body) }
    ),

  listWorkflowRules: (orgId: string) =>
    request<WorkflowRule[]>(`/api/v1/organizations/${orgId}/workflows`),
  createWorkflowRule: (
    orgId: string,
    body: {
      name: string;
      trigger_event: string;
      threshold_amount?: string;
      overdue_days?: number;
      action_type: string;
    }
  ) =>
    request<WorkflowRule>(`/api/v1/organizations/${orgId}/workflows`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  executeWorkflowRule: (orgId: string, ruleId: string) =>
    request<WorkflowExecution>(`/api/v1/organizations/${orgId}/workflows/${ruleId}/execute`, {
      method: "POST",
      body: JSON.stringify({}),
    }),

  listScheduledReports: (orgId: string) =>
    request<ScheduledReport[]>(`/api/v1/organizations/${orgId}/scheduled-reports`),
  createScheduledReport: (
    orgId: string,
    body: {
      name: string;
      report_type: string;
      format?: string;
      frequency: string;
      recipient_email: string;
      next_run_date: string;
    }
  ) =>
    request<ScheduledReport>(`/api/v1/organizations/${orgId}/scheduled-reports`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  runScheduledReports: (orgId: string) =>
    request<ScheduledReport[]>(`/api/v1/organizations/${orgId}/scheduled-reports/run-due`, {
      method: "POST",
      body: JSON.stringify({}),
    }),

  listPortalTokens: (orgId: string) =>
    request<PortalTokenRecord[]>(`/api/v1/organizations/${orgId}/portals`),
  createPortalToken: (
    orgId: string,
    body: {
      portal_type: "customer" | "vendor";
      customer_id?: string;
      supplier_id?: string;
      label?: string;
    }
  ) =>
    request<CreatePortalTokenResponse>(`/api/v1/organizations/${orgId}/portals`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  revokePortalToken: (orgId: string, tokenId: string) =>
    request<void>(`/api/v1/organizations/${orgId}/portals/${tokenId}/revoke`, {
      method: "POST",
    }),

  listTdsDeductions: (orgId: string) =>
    request<TdsDeduction[]>(`/api/v1/organizations/${orgId}/india/tds`),
  deductTds: (
    orgId: string,
    body: {
      section_code: string;
      supplier_id: string;
      bill_id?: string;
      deduction_date: string;
      gross_amount: string;
      tds_rate: string;
    }
  ) =>
    request<TdsDeduction>(`/api/v1/organizations/${orgId}/india/tds`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  listGstr2b: (orgId: string) =>
    request<Gstr2bReconciliation[]>(`/api/v1/organizations/${orgId}/india/gstr2b`),
  reconcileGstr2b: (
    orgId: string,
    body: {
      return_period: string;
      entries: Array<{
        supplier_gstin: string;
        supplier_name: string;
        invoice_number: string;
        invoice_date: string;
        taxable_value: string;
        tax_amount: string;
      }>;
    }
  ) =>
    request<Gstr2bReconciliation>(`/api/v1/organizations/${orgId}/india/gstr2b/reconcile`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  listEInvoices: (orgId: string) =>
    request<IndiaEInvoiceRecord[]>(`/api/v1/organizations/${orgId}/india/einvoices`),
  generateEInvoice: (
    orgId: string,
    body: {
      document_type: "einvoice" | "eway_bill";
      invoice_id?: string;
      challan_id?: string;
      vehicle_number?: string;
    }
  ) =>
    request<IndiaEInvoiceRecord>(`/api/v1/organizations/${orgId}/india/einvoices/generate`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // AI Assistant (OpenRouter Chat & Tool Execution)
  getAiConfig: (orgId: string) =>
    request<AiChatConfigView>(`/api/v1/organizations/${orgId}/ai/config`),

  updateAiConfig: (
    orgId: string,
    body: {
      default_model?: string;
      temperature?: string;
      max_tokens?: number;
      allow_tool_execution?: boolean;
      custom_system_prompt?: string;
    }
  ) =>
    request<AiChatConfigView>(`/api/v1/organizations/${orgId}/ai/config`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),

  listAiSessions: (orgId: string) =>
    request<AiChatSession[]>(`/api/v1/organizations/${orgId}/ai/sessions`),

  getAiSession: (orgId: string, sessionId: string) =>
    request<AiChatSessionDetail>(`/api/v1/organizations/${orgId}/ai/sessions/${sessionId}`),

  deleteAiSession: (orgId: string, sessionId: string) =>
    request<void>(`/api/v1/organizations/${orgId}/ai/sessions/${sessionId}`, {
      method: "DELETE",
    }),

  sendAiChat: (
    orgId: string,
    body: {
      session_id?: string;
      message: string;
      model?: string;
      execute_actions?: boolean;
      voice_mode?: boolean;
      attachment?: {
        file_name: string;
        mime_type?: string;
        content_base64: string;
        category?: string;
      };
      attachment_document_ids?: string[];
    }
  ) =>
    request<SendAiChatResponse>(`/api/v1/organizations/${orgId}/ai/chat`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
};
