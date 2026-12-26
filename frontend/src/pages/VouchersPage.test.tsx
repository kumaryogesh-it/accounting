import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { VouchersPage } from "./VouchersPage";
import { api, setStoredTokens } from "../services/api";

describe("VouchersPage", () => {
  it("renders all 8 voucher tabs and lists debit notes and receipt/payment vouchers", async () => {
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
        "quote:read",
        "quote:manage",
        "invoice:read",
        "invoice:create",
        "bill:read",
        "bill:create",
        "payment:read",
        "payment:create",
        "credit_note:read",
        "credit_note:manage",
        "debit_note:read",
        "debit_note:manage",
        "debit_note:approve",
        "journal:read",
        "journal:create",
        "customer:read",
        "supplier:read",
        "account:read",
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
      per_page: 100,
      total: 1,
    });
    vi.spyOn(api, "listQuotes").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
    vi.spyOn(api, "listCustomers").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
    vi.spyOn(api, "listSuppliers").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
    vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 200, total: 0 });
    vi.spyOn(api, "listTaxCodes").mockResolvedValue([]);
    vi.spyOn(api, "listBills").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
    vi.spyOn(api, "listInvoices").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
    vi.spyOn(api, "listDebitNotes").mockResolvedValue({
      items: [
        {
          id: "dn1",
          tenant_id: "t1",
          organization_id: "o1",
          debit_type: "vendor_debit",
          debit_note_number: "DN-2026-00001",
          customer_id: null,
          supplier_id: "s1",
          party_name: "CloudScale Infra",
          invoice_id: null,
          bill_id: null,
          reference_number: null,
          issue_date: "2026-12-20",
          currency_code: "USD",
          exchange_rate: "1.0",
          subtotal: "100.00",
          tax_total: "0.00",
          total_amount: "100.00",
          amount_applied: "0.00",
          functional_total: "100.00",
          status: "draft",
          reason: "Return",
          control_account_id: null,
          journal_entry_id: null,
          created_by: "u1",
          approved_by: null,
          approved_at: null,
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 100,
      total: 1,
    });
    vi.spyOn(api, "listPaymentVouchers").mockResolvedValue({
      items: [
        {
          id: "p1",
          tenant_id: "t1",
          organization_id: "o1",
          payment_number: "RCP-2026-00001",
          payment_type: "customer_receipt",
          invoice_id: null,
          invoice_number: null,
          bill_id: null,
          bill_number: null,
          customer_id: "c1",
          customer_name: "Metro Retail",
          supplier_id: null,
          supplier_name: null,
          payment_date: "2026-12-20",
          currency_code: "USD",
          exchange_rate: "1.0",
          amount: "250.00",
          functional_amount: "250.00",
          payment_method: "bank_transfer",
          reference: "UTR-01",
          notes: "Advance",
          cash_account_id: "a1",
          cash_account_code: "1010",
          cash_account_name: "Cash",
          offset_account_id: "a2",
          offset_account_code: "1100",
          offset_account_name: "Accounts Receivable",
          journal_entry_id: "j1",
          created_by: "u1",
          created_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 100,
      total: 1,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter initialEntries={["/vouchers"]}>
                <VouchersPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText(/Vouchers & Accounting Entries/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Quotation$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Sales$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Purchase$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Payment$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Receipt$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Credit Note$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Debit Note$/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Journal Entry$/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Debit Note$/i }));
    expect(await screen.findByText("DN-2026-00001")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Receipt$/i }));
    expect(await screen.findByText("RCP-2026-00001")).toBeInTheDocument();
  });
});
