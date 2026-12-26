import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Archive, BookOpen, Plus, Search, Sparkles } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { AccountBalance } from "../types/api";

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

  const { data: accounts } = useQuery({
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
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Create or select an active organization to manage its Chart of Accounts.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Chart of Accounts</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Hierarchical double-entry ledger accounts
          </p>
        </div>

        <div className="flex flex-wrap gap-2">
          {hasPermission("account:create") && (
            <>
              <button
                type="button"
                onClick={() => templateMutation.mutate("ifrs_standard")}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-xs font-medium text-slate-700"
              >
                <Sparkles className="w-3.5 h-3.5 text-brand-600" />
                Apply IFRS Template
              </button>
              <button
                type="button"
                onClick={() => templateMutation.mutate("us_gaap_standard")}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-xs font-medium text-slate-700"
              >
                <Sparkles className="w-3.5 h-3.5 text-emerald-600" />
                Apply US GAAP Template
              </button>
              <button
                type="button"
                onClick={() => setShowCreate((v) => !v)}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
              >
                <Plus className="w-4 h-4" />
                New Account
              </button>
            </>
          )}
        </div>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      {selectedBalance && (
        <div className="bg-slate-900 text-white rounded-xl p-5 flex flex-wrap items-center justify-between gap-4">
          <div>
            <div className="text-xs text-slate-400">
              {selectedBalance.code} · {selectedBalance.account_type} (normal {selectedBalance.normal_balance})
            </div>
            <div className="text-lg font-semibold">{selectedBalance.name}</div>
          </div>
          <div className="flex gap-6 text-sm">
            <div>
              <div className="text-xs text-slate-400">Debits</div>
              <div className="font-mono font-semibold">{selectedBalance.debit_total}</div>
            </div>
            <div>
              <div className="text-xs text-slate-400">Credits</div>
              <div className="font-mono font-semibold">{selectedBalance.credit_total}</div>
            </div>
            <div>
              <div className="text-xs text-slate-400">Net Balance</div>
              <div className="font-mono font-bold text-emerald-300">
                {selectedBalance.net_balance} {activeOrg?.functional_currency}
              </div>
            </div>
          </div>
        </div>
      )}

      {showCreate && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">Create Ledger Account</h2>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Code</label>
              <input
                value={code}
                onChange={(e) => setCode(e.target.value)}
                placeholder="1050"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Name</label>
              <input
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Petty Cash"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Category</label>
              <select
                value={accountType}
                onChange={(e) => setAccountType(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {ACCOUNT_TYPES.map((t) => (
                  <option key={t} value={t}>
                    {t.replace(/_/g, " ")}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Parent Account</label>
              <select
                value={parentId}
                onChange={(e) => setParentId(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="">None (Top-Level)</option>
                {accounts?.items.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </select>
            </div>
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowCreate(false)}
              className="px-3 py-2 rounded-lg border border-slate-300 text-sm"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={createMutation.isPending || !code.trim() || !name.trim()}
              onClick={() => createMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 text-white text-sm font-medium disabled:opacity-50"
            >
              Create Account
            </button>
          </div>
        </div>
      )}

      <div className="flex flex-wrap gap-3">
        <div className="relative flex-1 min-w-[220px]">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-3" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search by code or account name..."
            className="w-full pl-9 pr-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          />
        </div>
        <select
          value={typeFilter}
          onChange={(e) => setTypeFilter(e.target.value)}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">All Categories</option>
          {ACCOUNT_TYPES.map((t) => (
            <option key={t} value={t}>
              {t.replace(/_/g, " ")}
            </option>
          ))}
        </select>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-5 py-3 font-medium">Code</th>
              <th className="px-5 py-3 font-medium">Account Name</th>
              <th className="px-5 py-3 font-medium">Category</th>
              <th className="px-5 py-3 font-medium">Normal Balance</th>
              <th className="px-5 py-3 font-medium">Status</th>
              <th className="px-5 py-3 font-medium text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {accounts?.items.map((acc) => (
              <tr key={acc.id} className="hover:bg-slate-50">
                <td className="px-5 py-3 font-mono text-xs font-semibold text-slate-800">
                  {acc.code}
                </td>
                <td className="px-5 py-3">
                  <div className="flex items-center gap-2">
                    <BookOpen className="w-3.5 h-3.5 text-slate-400" />
                    <span className={acc.parent_id ? "text-slate-800" : "font-semibold text-slate-900"}>
                      {acc.name}
                    </span>
                  </div>
                </td>
                <td className="px-5 py-3 text-xs capitalize text-slate-600">
                  {acc.account_type.replace(/_/g, " ")}
                </td>
                <td className="px-5 py-3">
                  <span
                    className={`px-2 py-0.5 rounded text-xs font-mono ${
                      acc.normal_balance === "debit"
                        ? "bg-blue-50 text-blue-700"
                        : "bg-purple-50 text-purple-700"
                    }`}
                  >
                    {acc.normal_balance}
                  </span>
                </td>
                <td className="px-5 py-3 text-xs">
                  {acc.is_active ? (
                    <span className="text-emerald-700 font-medium">Active</span>
                  ) : (
                    <span className="text-slate-400">Archived</span>
                  )}
                </td>
                <td className="px-5 py-3 text-right space-x-3">
                  <button
                    type="button"
                    onClick={() => loadBalance(acc.id)}
                    className="text-xs text-brand-600 hover:underline font-medium"
                  >
                    Balance
                  </button>
                  {acc.is_active && hasPermission("account:archive") && (
                    <button
                      type="button"
                      onClick={() => archiveMutation.mutate(acc.id)}
                      className="inline-flex items-center gap-1 text-xs text-slate-500 hover:text-red-600"
                    >
                      <Archive className="w-3 h-3" />
                      Archive
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
