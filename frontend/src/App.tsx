import { useEffect } from "react";
import { BrowserRouter, Navigate, Route, Routes, useLocation } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuthProvider, useAuth } from "./hooks/useAuth";
import { ActiveOrgProvider } from "./hooks/useActiveOrg";
import { I18nProvider } from "./hooks/useI18n";
import { ThemeProvider } from "./hooks/useTheme";
import { AppShell } from "./layouts/AppShell";
import { AuthPage } from "./pages/AuthPage";
import { DashboardPage } from "./pages/DashboardPage";
import { OrganizationsPage } from "./pages/OrganizationsPage";
import { OrganizationDetailPage } from "./pages/OrganizationDetailPage";
import { ChartOfAccountsPage } from "./pages/ChartOfAccountsPage";
import { PeriodsPage } from "./pages/PeriodsPage";
import { JournalsPage } from "./pages/JournalsPage";
import { LedgerPage } from "./pages/LedgerPage";
import { VouchersPage } from "./pages/VouchersPage";
import { OperationsHubPage } from "./pages/OperationsHubPage";
import { ControlsCompliancePage } from "./pages/ControlsCompliancePage";
import { CurrenciesPage } from "./pages/CurrenciesPage";
import { AccountsReceivablePage } from "./pages/AccountsReceivablePage";
import { AccountsPayablePage } from "./pages/AccountsPayablePage";
import { BankingPage } from "./pages/BankingPage";
import { AssetsPage } from "./pages/AssetsPage";
import { DocumentsPage } from "./pages/DocumentsPage";
import { InventoryPage } from "./pages/InventoryPage";
import { PayrollPage } from "./pages/PayrollPage";
import { TaxationPage } from "./pages/TaxationPage";
import { ReportsPage } from "./pages/ReportsPage";
import { IntegrationsPage } from "./pages/IntegrationsPage";
import { AiAssistantPage } from "./pages/AiAssistantPage";
import { TeamPage } from "./pages/TeamPage";
import { McpPage } from "./pages/McpPage";
import { AuditPage } from "./pages/AuditPage";
import { ErrorLogsPage } from "./pages/ErrorLogsPage";
import { ErrorBoundary } from "./components/ErrorBoundary";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      gcTime: 5 * 60_000,
      refetchOnWindowFocus: false,
      retry: 1,
    },
  },
});

function ScrollToTop() {
  const { pathname } = useLocation();
  useEffect(() => {
    window.scrollTo({ top: 0, left: 0, behavior: "auto" });
  }, [pathname]);
  return null;
}

function ProtectedRoute({ children }: { children: React.ReactNode }) {
  const { me, isLoading } = useAuth();
  if (isLoading) {
    return (
      <div className="min-h-screen flex items-center justify-center text-sm text-slate-500">
        Loading workspace...
      </div>
    );
  }
  if (!me) {
    return <Navigate to="/auth" replace />;
  }
  return <>{children}</>;
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <BrowserRouter>
                <ScrollToTop />
                <Routes>
                  <Route path="/auth" element={<AuthPage />} />
                  <Route
                    path="/"
                    element={
                      <ProtectedRoute>
                        <AppShell />
                      </ProtectedRoute>
                    }
                  >
                    <Route index element={<DashboardPage />} />
                    <Route path="vouchers" element={<VouchersPage />} />
                    <Route path="operations" element={<OperationsHubPage />} />
                    <Route path="compliance" element={<ControlsCompliancePage />} />
                    <Route path="accounting/accounts" element={<ChartOfAccountsPage />} />
                    <Route path="accounting/periods" element={<PeriodsPage />} />
                    <Route path="accounting/journals" element={<JournalsPage />} />
                    <Route path="accounting/ledger" element={<LedgerPage />} />
                    <Route path="accounting/currencies" element={<CurrenciesPage />} />
                    <Route path="reports" element={<ReportsPage />} />
                    <Route path="receivables" element={<AccountsReceivablePage />} />
                    <Route path="payables" element={<AccountsPayablePage />} />
                    <Route path="sales/invoices" element={<AccountsReceivablePage />} />
                    <Route path="purchases/bills" element={<AccountsPayablePage />} />
                    <Route path="banking" element={<BankingPage />} />
                    <Route path="documents" element={<DocumentsPage />} />
                    <Route path="assets" element={<AssetsPage />} />
                    <Route path="inventory" element={<InventoryPage />} />
                    <Route path="payroll" element={<PayrollPage />} />
                    <Route path="taxation" element={<TaxationPage />} />
                    <Route path="organizations" element={<OrganizationsPage />} />
                    <Route path="organizations/:id" element={<OrganizationDetailPage />} />
                    <Route path="team" element={<TeamPage />} />
                    <Route path="mcp" element={<McpPage />} />
                    <Route path="assistant" element={<AiAssistantPage />} />
                    <Route path="integrations" element={<IntegrationsPage />} />
                    <Route path="audit" element={<AuditPage />} />
                    <Route path="errors" element={<ErrorLogsPage />} />
                  </Route>
                </Routes>
              </BrowserRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </ThemeProvider>
    </QueryClientProvider>
  );
}

export function RootApp() {
  return (
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  );
}

export default RootApp;
