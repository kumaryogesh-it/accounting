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
