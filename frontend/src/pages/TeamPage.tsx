import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { UserPlus } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";

export function TeamPage() {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [email, setEmail] = useState("");
  const [fullName, setFullName] = useState("");
  const [password, setPassword] = useState("");
  const [roleSlug, setRoleSlug] = useState("accountant");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: members } = useQuery({
    queryKey: ["tenant-members"],
    queryFn: api.listMembers,
  });

  const { data: roles } = useQuery({
    queryKey: ["rbac-roles"],
    queryFn: api.listRoles,
    enabled: hasPermission("role:read"),
  });

  const addMutation = useMutation({
    mutationFn: api.addMember,
    onSuccess: () => {
      setErrorMsg(null);
      setEmail("");
      setFullName("");
      setPassword("");
      queryClient.invalidateQueries({ queryKey: ["tenant-members"] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to add team member");
    },
  });

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold text-slate-900">Team & Role-Based Access Control</h1>
        <p className="text-sm text-slate-500 mt-1">
          Manage tenant members and inspect RBAC permission matrices
        </p>
      </div>

      {hasPermission("tenant:manage_users") && (
        <div className="bg-white rounded-xl border border-slate-200 p-6">
          <h2 className="text-base font-semibold text-slate-900 mb-4 flex items-center gap-2">
            <UserPlus className="w-4 h-4 text-brand-600" />
            Add Team Member
          </h2>
          {errorMsg && (
            <div className="mb-4 p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
              {errorMsg}
            </div>
          )}
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <input
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="Email address"
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="text"
              value={fullName}
              onChange={(e) => setFullName(e.target.value)}
              placeholder="Full name (for new user)"
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Initial password (min 8)"
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <div className="flex gap-2">
              <select
                value={roleSlug}
                onChange={(e) => setRoleSlug(e.target.value)}
                className="flex-1 px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {roles
                  ?.filter((r) => r.slug !== "super_admin")
                  .map((r) => (
                    <option key={r.id} value={r.slug}>
                      {r.name}
                    </option>
                  ))}
              </select>
              <button
                type="button"
                disabled={addMutation.isPending}
                onClick={() =>
                  addMutation.mutate({
                    email,
                    full_name: fullName || undefined,
                    password: password || undefined,
                    role_slug: roleSlug,
                  })
                }
                className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
              >
                Add
              </button>
            </div>
          </div>
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 font-semibold text-slate-900">
          Tenant Members
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-6 py-3 font-medium">Name</th>
              <th className="px-6 py-3 font-medium">Email</th>
              <th className="px-6 py-3 font-medium">Role</th>
              <th className="px-6 py-3 font-medium">Status</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {members?.map((m) => (
              <tr key={m.id}>
                <td className="px-6 py-3.5 font-medium text-slate-900">{m.full_name}</td>
                <td className="px-6 py-3.5 text-slate-600">{m.email}</td>
                <td className="px-6 py-3.5">
                  <span className="px-2 py-0.5 rounded bg-brand-50 text-brand-700 text-xs font-medium">
                    {m.role_name}
                  </span>
                </td>
                <td className="px-6 py-3.5 text-emerald-700">{m.status}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {roles && (
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
          <div className="px-6 py-4 border-b border-slate-200 font-semibold text-slate-900">
            System Roles & Permissions
          </div>
          <div className="divide-y divide-slate-100">
            {roles.map((r) => (
              <div key={r.id} className="p-6">
                <div className="flex items-center justify-between mb-2">
                  <div className="font-semibold text-slate-900">{r.name}</div>
                  <span className="font-mono text-xs text-slate-500">{r.slug}</span>
                </div>
                <p className="text-xs text-slate-500 mb-3">{r.description}</p>
                <div className="flex flex-wrap gap-1.5">
                  {r.permissions.map((p) => (
                    <span
                      key={p}
                      className="px-2 py-0.5 rounded bg-slate-100 text-slate-700 font-mono text-[11px]"
                    >
                      {p}
                    </span>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
