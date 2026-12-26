import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Archive, BookOpen, Plus, Search, Sparkles } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { Account, AccountBalance } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  Field,
  Input,
  PageHeader,
  Select,
} from "../components/ui";

const ACCOUNT_TYPES = [
  "assets",
  "liabilities",
  "equity",
  "revenue",
  "cost_of_goods_sold",
  "expenses",
  "other_income",
  "other_expenses",
] as const;

export function ChartOfAccountsPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [typeFilter, setTypeFilter] = useState("");
  const [search, setSearch] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [selectedBalance, setSelectedBalance] = useState<AccountBalance | null>(null);

  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [accountType, setAccountType] = useState<string>("assets");
  const [parentId, setParentId] = useState("");
  const [description, setDescription] = useState("");

  const { data: accounts, isLoading } = useQuery({
    queryKey: ["accounts", activeOrgId, { typeFilter, search }],
    queryFn: () =>
      api.listAccounts(activeOrgId!, {
        account_type: typeFilter || undefined,
        search: search || undefined,
      }),
    enabled: Boolean(activeOrgId),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      api.createAccount(activeOrgId!, {
        code,
        name,
        account_type: accountType,
        parent_id: parentId || undefined,
        description: description || undefined,
      }),
    onSuccess: () => {
      setErrorMsg(null);
      setCode("");
      setName("");
      setDescription("");
      setShowCreate(false);
      queryClient.invalidateQueries({ queryKey: ["accounts", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create account"),
  });

  const templateMutation = useMutation({
    mutationFn: (tpl: "ifrs_standard" | "us_gaap_standard") =>
      api.applyAccountTemplate(activeOrgId!, tpl),
    onSuccess: () => {
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["accounts", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to apply template"),
  });

  const archiveMutation = useMutation({
    mutationFn: (accId: string) => api.archiveAccount(activeOrgId!, accId),
    onSuccess: () => {
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["accounts", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Cannot archive account"),
  });

  const loadBalance = async (accId: string) => {
    if (!activeOrgId) return;
    const bal = await api.getAccountBalance(activeOrgId, accId);
    setSelectedBalance(bal);
  };

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Create or select an active organization to manage its Chart of Accounts.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Chart of Accounts"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? ""
        }) — Hierarchical double-entry ledger accounts`}
        actions={
          hasPermission("account:create") && (
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                size="sm"
                icon={<Sparkles className="w-3.5 h-3.5 text-brand-500" />}
                onClick={() => templateMutation.mutate("ifrs_standard")}
              >
                Apply IFRS Template
              </Button>
              <Button
                variant="outline"
                size="sm"
                icon={<Sparkles className="w-3.5 h-3.5 text-emerald-500" />}
                onClick={() => templateMutation.mutate("us_gaap_standard")}
              >
                Apply US GAAP Template
              </Button>
              <Button
                size="sm"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => setShowCreate((v) => !v)}
              >
                New Account
              </Button>
            </div>
          )
        }
      />

      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      {selectedBalance && (
        <div className="rounded-xl bg-[#0b0f19] text-white border border-white/10 p-5 flex flex-wrap items-center justify-between gap-4 shadow-card">
          <div>
            <div className="text-xs text-slate-400">
              {selectedBalance.code} · {selectedBalance.account_type} (normal{" "}
              {selectedBalance.normal_balance})
            </div>
            <div className="text-lg font-semibold mt-0.5">{selectedBalance.name}</div>
          </div>
          <div className="flex flex-wrap gap-6 text-sm">
            <div>
              <div className="text-xs text-slate-400">Debits</div>
              <div className="font-mono font-semibold tabular-nums">
                {selectedBalance.debit_total}
              </div>
            </div>
            <div>
              <div className="text-xs text-slate-400">Credits</div>
              <div className="font-mono font-semibold tabular-nums">
                {selectedBalance.credit_total}
              </div>
            </div>
            <div>
              <div className="text-xs text-slate-400">Net Balance</div>
              <div className="font-mono font-bold text-emerald-400 tabular-nums">
                {selectedBalance.net_balance} {activeOrg?.functional_currency}
              </div>
            </div>
          </div>
        </div>
      )}

      {showCreate && (
        <Card>
          <CardHeader title="Create Ledger Account" />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <Field label="Code">
                <Input
                  value={code}
                  onChange={(e) => setCode(e.target.value)}
                  placeholder="1050"
                />
              </Field>
              <Field label="Name">
                <Input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Petty Cash"
                />
              </Field>
              <Field label="Category">
                <Select value={accountType} onChange={(e) => setAccountType(e.target.value)}>
                  {ACCOUNT_TYPES.map((t) => (
                    <option key={t} value={t}>
                      {t.replace(/_/g, " ")}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Parent Account">
                <Select value={parentId} onChange={(e) => setParentId(e.target.value)}>
                  <option value="">None (Top-Level)</option>
                  {accounts?.items.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" onClick={() => setShowCreate(false)}>
                Cancel
              </Button>
              <Button
                disabled={createMutation.isPending || !code.trim() || !name.trim()}
                loading={createMutation.isPending}
                onClick={() => createMutation.mutate()}
              >
                Create Account
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <div className="flex flex-wrap gap-3">
        <div className="relative flex-1 min-w-[220px]">
          <Search className="w-4 h-4 text-[var(--text-muted)] absolute left-3 top-2.5" />
          <Input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search by code or account name..."
            className="pl-9"
          />
        </div>
        <div className="w-52">
          <Select value={typeFilter} onChange={(e) => setTypeFilter(e.target.value)}>
            <option value="">All Categories</option>
            {ACCOUNT_TYPES.map((t) => (
              <option key={t} value={t}>
                {t.replace(/_/g, " ")}
              </option>
            ))}
          </Select>
        </div>
      </div>

      <DataTable<Account>
        data={accounts?.items ?? []}
        loading={isLoading}
        rowKey={(a) => a.id}
        hideToolbar
        columns={[
          {
            key: "code",
            header: "Code",
            sortValue: (a) => a.code,
            render: (acc) => (
              <span className="font-mono text-xs font-semibold text-[var(--text-primary)]">
                {acc.code}
              </span>
            ),
          },
          {
            key: "name",
            header: "Account Name",
            sortValue: (a) => a.name,
            render: (acc) => (
              <div className="flex items-center gap-2">
                <BookOpen className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                <span
                  className={
                    acc.parent_id
                      ? "text-[var(--text-secondary)]"
                      : "font-semibold text-[var(--text-primary)]"
                  }
                >
                  {acc.name}
                </span>
              </div>
            ),
          },
          {
            key: "category",
            header: "Category",
            sortValue: (a) => a.account_type,
            render: (acc) => (
              <span className="text-xs capitalize text-[var(--text-secondary)]">
                {acc.account_type.replace(/_/g, " ")}
              </span>
            ),
          },
          {
            key: "normal_balance",
            header: "Normal Balance",
            sortValue: (a) => a.normal_balance,
            render: (acc) => (
              <Badge variant={acc.normal_balance === "debit" ? "info" : "brand"}>
                <span className="font-mono">{acc.normal_balance}</span>
              </Badge>
            ),
          },
          {
            key: "status",
            header: "Status",
            sortValue: (a) => (a.is_active ? "active" : "archived"),
            render: (acc) => (
              <Badge variant={acc.is_active ? "success" : "neutral"} dot>
                {acc.is_active ? "Active" : "Archived"}
              </Badge>
            ),
          },
          {
            key: "actions",
            header: "Actions",
            align: "right",
            render: (acc) => (
              <div className="inline-flex items-center gap-3">
                <button
                  type="button"
                  onClick={() => loadBalance(acc.id)}
                  className="text-xs text-brand-600 dark:text-brand-400 hover:underline font-medium"
                >
                  Balance
                </button>
                {acc.is_active && hasPermission("account:archive") && (
                  <button
                    type="button"
                    onClick={() => archiveMutation.mutate(acc.id)}
                    className="inline-flex items-center gap-1 text-xs text-[var(--text-muted)] hover:text-rose-600"
                  >
                    <Archive className="w-3 h-3" />
                    Archive
                  </button>
                )}
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
