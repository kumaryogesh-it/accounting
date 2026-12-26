# Frontend Architecture & Component Functions

The frontend is a React 18 + TypeScript + Vite single-page application styled with Tailwind CSS (`darkMode: "class"`). All accounting calculations remain exclusively in the Rust backend; the frontend strictly handles presentation, form validation, internationalization formatting, theme state, and API transport.

---

## 1. Providers & Global Hooks (`frontend/src/hooks/`)

- **`AuthProvider` & `useAuth` (`useAuth.tsx`)**: Manages JWT access/refresh lifecycle (`me`, `onAuthSuccess`, `logout`) and RBAC permission helpers (`hasPermission(code)`).
- **`ActiveOrgProvider` & `useActiveOrg` / `useOptionalActiveOrg` (`useActiveOrg.tsx`)**: Fetches up to 100 active companies for the signed-in tenant, persists active company selection per user (`localStorage`), and passes `activeOrg` & `activeOrgId` cleanly so switching companies remounts `<Outlet key={activeOrgId} />` without stale form leakage.
- **`I18nProvider` & `useI18n` (`useI18n.tsx`)**: Provides active locale (`en`, `ar`, `es`, `fr`, `hi`), automatic RTL toggle (`document.documentElement.dir = "rtl"` for Arabic), and dictionary lookup `t`.
- **`ThemeProvider` & `useTheme` (`useTheme.tsx`)**: Persists Light/Dark preference (`ledgerai_theme`) and toggles `html.dark` class cleanly across all surfaces.

---

## 2. API Transport & Client Error Ingestion (`frontend/src/services/api.ts`)

- Token helpers: `getStoredAccessToken()`, `setStoredTokens(access, refresh)`, `clearStoredTokens()`.
- `ApiError`: Typed error carrying HTTP `status`, canonical `code`, and `message`.
- `reportClientError(payload)`: Non-blocking error telemetry posted to `POST /api/v1/error-logs/client` from `ErrorBoundary` and `window.onerror`/`unhandledrejection`.
- `api`: Typed wrappers for every backend REST domain:
  - Auth & Tenants: `register`, `login`, `refresh`, `logout`, `me`, `updateUserPreferences`, `getCurrentTenant`, `updateCurrentTenant`, `listMembers`, `addMember`, `listRoles`, `listPermissions`, `listMcpTokens`, `createMcpToken`, `revokeMcpToken`, `listAuditLogs`, `listErrorLogs`, `resolveErrorLog`.
  - Organizations & Accounting: `listCurrencies`, `listOrganizations`, `getOrganization`, `createOrganization`, `updateOrganization`, `archiveOrganization`, `updateOrganizationSettings`, `listAccounts`, `createAccount`, `applyAccountTemplate`, `getAccountBalance`, `archiveAccount`, `listPeriods`, `createPeriod`, `generateFiscalYear`, `lockPeriod`, `closePeriod`, `reopenPeriod`, `listJournals`, `getJournal`, `createJournal`, `submitJournal`, `approveJournal`, `postJournal`, `reverseJournal`, `deleteDraftJournal`, `listLedgerEntries`, `getTrialBalance`, `getAccountingSummary`.
  - Currencies & FX: `listExchangeRates`, `setExchangeRate`, `lookupExchangeRate`, `convertCurrency`, `listRevaluations`, `revalueCurrencies`.
  - AP / AR & Banking: `listCustomers`, `createCustomer`, `listInvoices`, `createInvoice`, `getInvoice`, `approveInvoice`, `sendInvoice`, `recordInvoicePayment`, `cancelInvoice`, `getArAging`, `getCustomerStatement`, `listSuppliers`, `createSupplier`, `listBills`, `createBill`, `getBill`, `approveBill`, `payBill`, `cancelBill`, `getApAging`, `getSupplierStatement`, `listBankAccounts`, `createBankAccount`, `listBankTransactions`, `importBankTransactions`, `listBankReconciliations`, `startBankReconciliation`, `getBankReconciliation`, `autoMatchReconciliation`, `matchReconciliationItem`, `unmatchReconciliationItem`, `recordBankAdjustment`, `completeBankReconciliation`.
  - Reporting & Exports: `getProfitAndLoss`, `getBalanceSheet`, `getCashFlow`, `downloadReportExport` (authenticated `fetch` streaming binary `Blob` downloads).
  - External Integrations: `listIntegrationProviders`, `listIntegrations`, `getIntegration`, `connectIntegration`, `disconnectIntegration`, `updateIntegrationAiPermissions`, `buildIntegrationAuthorizeUrl`, `testIntegrationConnection`, `readRemoteIntegrationData`, `writeRemoteIntegrationData`, `runIntegrationSync`, `listIntegrationMappings`.

---

## 3. Localization Formatters (`frontend/src/localization/`)

- `translations.ts`: Complete dictionaries `en`, `ar`, `es`, `fr`, `hi`, `DICTIONARIES`, and `SUPPORTED_LOCALES`.
- `format.ts`: `formatDecimalString` and `formatIsoDate` formatting canonical API decimals & dates according to organization locale preferences without mutating numerical precision.

---

## 4. Layout, Shared Views & Page Modules (`frontend/src/`)

- **`AppShell` (`layouts/AppShell.tsx`)**: Responsive desktop sidebar + mobile/tablet drawer, sticky frosted header, company switcher, Light/Dark switcher, `⌘K` Quick Jump Command Palette.
- **`ErrorBoundary` (`components/ErrorBoundary.tsx`)**: React render crash shield reporting stacks to backend `error_logs`.
- **`SubledgerViews` (`components/SubledgerViews.tsx`)**: Shared `AgingReportView` and `PartyDirectoryAndStatement` used across Receivables, Payables, and Financial Reports.
- **Design System (`components/ui/*`)**: `PageHeader`, `Card`/`CardHeader`/`CardBody`/`StatCard`, `Badge`/`statusBadgeVariant`, `Button`, `Tabs`, `Field`/`Input`/`Select`/`Textarea`, `Alert`, `Modal`, `EmptyState`, `SkeletonLine`/`TableSkeleton`, `DataTable`, `FinancialBarChart`, and `CompositionBar`.
- **Pages (`pages/*`)**: `AuthPage`, `DashboardPage`, `AccountsReceivablePage`, `InvoicesPage`, `AccountsPayablePage`, `BillsPage`, `BankingPage`, `ChartOfAccountsPage`, `JournalsPage`, `LedgerPage`, `ReportsPage`, `PeriodsPage`, `CurrenciesPage`, `OrganizationsPage`, `OrganizationDetailPage`, `TeamPage`, `McpPage`, `IntegrationsPage`, `AuditPage`, `ErrorLogsPage`.
