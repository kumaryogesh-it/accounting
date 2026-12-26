import type {
  AuthResponse,
  AuditLog,
  CreateMcpTokenResponse,
  Currency,
  ErrorLog,
  McpTokenRecord,
  MeResponse,
  Organization,
  OrganizationDetail,
  OrganizationSettings,
  PaginatedResponse,
  Permission,
  RoleWithPermissions,
  Tenant,
  TenantMember,
} from "../types/api";

const API_BASE = import.meta.env.VITE_API_BASE_URL ?? "";
const ACCESS_TOKEN_KEY = "accounting_access_token";
const REFRESH_TOKEN_KEY = "accounting_refresh_token";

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

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getStoredAccessToken();
  const headers = new Headers(init.headers);
  headers.set("Content-Type", "application/json");
  headers.set("x-source-interface", "web");
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  let res: Response;
  try {
    res = await fetch(`${API_BASE}${path}`, {
      ...init,
      headers,
    });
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

  logout: () => {
    const refresh_token = localStorage.getItem(REFRESH_TOKEN_KEY);
    if (!refresh_token) return Promise.resolve();
    return request<void>("/api/v1/auth/logout", {
      method: "POST",
      body: JSON.stringify({ refresh_token }),
    });
  },

  me: () => request<MeResponse>("/api/v1/auth/me"),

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

  listOrganizations: (params?: { status?: string; search?: string; page?: number }) => {
    const qs = new URLSearchParams();
    if (params?.status) qs.set("status", params.status);
    if (params?.search) qs.set("search", params.search);
    if (params?.page) qs.set("page", String(params.page));
    const query = qs.toString();
    return request<PaginatedResponse<Organization>>(
      `/api/v1/organizations${query ? `?${query}` : ""}`
    );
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
  }) =>
    request<OrganizationDetail>("/api/v1/organizations", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  getOrganization: (id: string) =>
    request<OrganizationDetail>(`/api/v1/organizations/${id}`),

  updateOrganization: (
    id: string,
    body: { name?: string; legal_name?: string; tax_id?: string; country_code?: string }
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

  listAuditLogs: (params?: { source_interface?: string; resource_type?: string; page?: number }) => {
    const qs = new URLSearchParams();
    if (params?.source_interface) qs.set("source_interface", params.source_interface);
    if (params?.resource_type) qs.set("resource_type", params.resource_type);
    if (params?.page) qs.set("page", String(params.page));
    const query = qs.toString();
    return request<PaginatedResponse<AuditLog>>(
      `/api/v1/audit-logs${query ? `?${query}` : ""}`
    );
  },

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
};
