use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};

use crate::auth::service::{
    AuthResponse, CreateMcpTokenRequest, CreateMcpTokenResponse, LoginRequest, LogoutRequest,
    McpTokenRecord, MeResponse, RefreshRequest, RegisterRequest, TenantSummary,
};
use crate::common::{
    error::{ErrorBody, ErrorResponse},
    pagination::PaginatedResponse,
};
use crate::modules::{
    accounting_periods::model::{AccountingPeriod, CreatePeriodRequest, GenerateFiscalYearRequest},
    audit::model::AuditLog,
    chart_of_accounts::model::{
        Account, AccountBalance, AccountHierarchyNode, ApplyTemplateRequest, CreateAccountRequest,
        UpdateAccountRequest,
    },
    currencies::model::{
        ConvertCurrencyRequest, ConvertCurrencyResponse, CurrencyRevaluation, ExchangeRate,
        ResolvedExchangeRate, RevalueCurrencyRequest, SetExchangeRateRequest,
    },
    error_logs::model::{ClientErrorReportRequest, ErrorLog},
    general_ledger::model::{
        AccountingSummary, GeneralLedgerEntry, TrialBalanceLine, TrialBalanceReport,
    },
    journal_entries::model::{
        CreateJournalRequest, JournalEntry, JournalEntryDetail, JournalLine, JournalLineInput,
        JournalValidationResult, ReverseJournalRequest, UpdateJournalRequest,
    },
    organizations::model::{
        CreateOrganizationRequest, Currency, Organization, OrganizationDetail,
        OrganizationSettings, UpdateOrganizationRequest, UpdateOrganizationSettingsRequest,
    },
    rbac::model::{Permission, Role, RoleWithPermissions},
    tenants::model::{AddTenantMemberRequest, Tenant, TenantMember, UpdateTenantRequest},
    users::model::{UpdateUserPreferencesRequest, UserProfile},
};

struct BearerSecurityAddon;

impl Modify for BearerSecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT or mcp_ token")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "AI-First Global Accounting Platform API",
        version = "0.1.0",
        description = "API-First, MCP-Native Multi-Tenant Accounting Backend (Phase 1)"
    ),
    modifiers(&BearerSecurityAddon),
    paths(
        crate::api::health::liveness,
        crate::api::health::readiness,
        crate::api::auth::register,
        crate::api::auth::login,
        crate::api::auth::refresh,
        crate::api::auth::logout,
        crate::api::auth::me,
        crate::api::auth::update_preferences,
        crate::api::tenants::get_current,
        crate::api::tenants::update_current,
        crate::api::tenants::list_members,
        crate::api::tenants::add_member,
        crate::api::organizations::list,
        crate::api::organizations::create,
        crate::api::organizations::get,
        crate::api::organizations::update,
        crate::api::organizations::archive,
        crate::api::organizations::get_settings,
        crate::api::organizations::update_settings,
        crate::api::organizations::list_currencies,
        crate::api::rbac::list_roles,
        crate::api::rbac::list_permissions,
        crate::api::mcp_tokens::list,
        crate::api::mcp_tokens::create,
        crate::api::mcp_tokens::revoke,
        crate::api::audit::list,
        crate::api::error_logs::list,
        crate::api::error_logs::resolve,
        crate::api::error_logs::ingest_client,
        crate::api::accounts::list,
        crate::api::accounts::create,
        crate::api::accounts::apply_template,
        crate::api::accounts::hierarchy,
        crate::api::accounts::get,
        crate::api::accounts::update,
        crate::api::accounts::archive,
        crate::api::accounts::balance,
        crate::api::periods::list,
        crate::api::periods::create,
        crate::api::periods::generate_fiscal_year,
        crate::api::periods::lock,
        crate::api::periods::close,
        crate::api::periods::reopen,
        crate::api::journals::list,
        crate::api::journals::create,
        crate::api::journals::get,
        crate::api::journals::update,
        crate::api::journals::delete_draft,
        crate::api::journals::validate,
        crate::api::journals::submit,
        crate::api::journals::approve,
        crate::api::journals::post_journal,
        crate::api::journals::reverse,
        crate::api::ledger::list_entries,
        crate::api::ledger::trial_balance,
        crate::api::ledger::summary,
        crate::api::currencies::list_rates,
        crate::api::currencies::set_rate,
        crate::api::currencies::lookup_rate,
        crate::api::currencies::convert,
        crate::api::currencies::list_revaluations,
        crate::api::currencies::revalue,
    ),
    components(
        schemas(
            crate::api::health::HealthResponse,
            crate::api::error_logs::ClientErrorAccepted,
            ErrorResponse,
            ErrorBody,
            RegisterRequest,
            LoginRequest,
            RefreshRequest,
            LogoutRequest,
            AuthResponse,
            MeResponse,
            TenantSummary,
            UserProfile,
            Tenant,
            UpdateTenantRequest,
            TenantMember,
            AddTenantMemberRequest,
            Currency,
            Organization,
            OrganizationSettings,
            OrganizationDetail,
            CreateOrganizationRequest,
            UpdateOrganizationRequest,
            UpdateOrganizationSettingsRequest,
            PaginatedResponse<Organization>,
            Role,
            Permission,
            RoleWithPermissions,
            CreateMcpTokenRequest,
            McpTokenRecord,
            CreateMcpTokenResponse,
            AuditLog,
            PaginatedResponse<AuditLog>,
            ErrorLog,
            ClientErrorReportRequest,
            PaginatedResponse<ErrorLog>,
            Account,
            AccountBalance,
            AccountHierarchyNode,
            CreateAccountRequest,
            UpdateAccountRequest,
            ApplyTemplateRequest,
            PaginatedResponse<Account>,
            AccountingPeriod,
            CreatePeriodRequest,
            GenerateFiscalYearRequest,
            JournalEntry,
            JournalLine,
            JournalEntryDetail,
            JournalLineInput,
            CreateJournalRequest,
            UpdateJournalRequest,
            ReverseJournalRequest,
            JournalValidationResult,
            PaginatedResponse<JournalEntry>,
            GeneralLedgerEntry,
            PaginatedResponse<GeneralLedgerEntry>,
            TrialBalanceLine,
            TrialBalanceReport,
            AccountingSummary,
            UpdateUserPreferencesRequest,
            ExchangeRate,
            ResolvedExchangeRate,
            SetExchangeRateRequest,
            ConvertCurrencyRequest,
            ConvertCurrencyResponse,
            RevalueCurrencyRequest,
            CurrencyRevaluation,
        )
    )
)]
pub struct ApiDoc;
