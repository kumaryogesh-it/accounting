import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { PayrollPage } from "./PayrollPage";
import { api, setStoredTokens } from "../services/api";

function renderPayroll() {
  setStoredTokens("tok", "ref");
  vi.spyOn(api, "me").mockResolvedValue({
    user: {
      id: "u1",
      email: "admin@acme.com",
      full_name: "Admin",
      preferred_language: "en",
      is_active: true,
      is_super_admin: false,
      last_login_at: null,
      created_at: new Date().toISOString(),
    },
    tenant: {
      id: "t1",
      name: "Acme",
      slug: "acme",
      status: "active",
      plan: "standard",
      settings: {},
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    permissions: [
      "organization:list",
      "payroll:read",
      "payroll:manage",
      "payroll:approve",
      "payroll:pay",
    ],
    available_tenants: [],
  });
  vi.spyOn(api, "listOrganizations").mockResolvedValue({
    items: [
      {
        id: "o1",
        tenant_id: "t1",
        name: "Acme US",
        code: "ACME-US",
        legal_name: "Acme US Inc",
        tax_id: null,
        country_code: "US",
        functional_currency: "USD",
        status: "active",
        archived_at: null,
        created_by: "u1",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });
  vi.spyOn(api, "listEmployees").mockResolvedValue([
    {
      id: "emp-1",
      tenant_id: "t1",
      organization_id: "o1",
      employee_code: "EMP-1001",
      full_name: "Elena Rostova",
      email: "elena@acme.io",
      department: "Executive",
      job_title: "CFO",
      pay_frequency: "monthly",
      currency_code: "USD",
      base_salary: "14500.00",
      tax_rate_percent: "24.00",
      deduction_amount: "350.00",
      employer_tax_rate_percent: "7.65",
      expense_account_id: "acc-pay",
      status: "active",
      hired_at: "2024-02-01",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "listPayrollRuns").mockResolvedValue([
    {
      id: "run-1",
      tenant_id: "t1",
      organization_id: "o1",
      run_number: "PR-2026-00001",
      period_start: "2026-12-01",
      period_end: "2026-12-31",
      pay_date: "2026-12-31",
      currency_code: "USD",
      status: "paid",
      total_gross: "14500.00",
      total_employee_taxes: "3480.00",
      total_deductions: "350.00",
      total_net: "10670.00",
      total_employer_taxes: "1109.25",
      accrual_journal_entry_id: "je-accrual",
      payment_journal_entry_id: "je-pay",
      notes: "December 2026 Payroll",
      approved_at: new Date().toISOString(),
      paid_at: new Date().toISOString(),
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "getPayrollSummary").mockResolvedValue({
    active_employees_count: 1,
    total_monthly_base_salary: "14500.00",
    total_net_runs: "10670.00",
    paid_runs_count: 1,
  });

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <PayrollPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("PayrollPage", () => {
  it("renders payroll runs and switches to employees roster", async () => {
    renderPayroll();

    await waitFor(() => {
      expect(screen.getByText("PR-2026-00001")).toBeTruthy();
      expect(screen.getByText("paid")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Employees"));

    await waitFor(() => {
      expect(screen.getByText("EMP-1001")).toBeTruthy();
      expect(screen.getByText("Elena Rostova")).toBeTruthy();
    });
  });
});
