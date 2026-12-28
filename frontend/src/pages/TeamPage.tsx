import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Shield, UserPlus, Users } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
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
  statusBadgeVariant,
} from "../components/ui";
import type { TenantMember } from "../types/api";

export function TeamPage() {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [email, setEmail] = useState("");
  const [fullName, setFullName] = useState("");
  const [password, setPassword] = useState("");
  const [roleSlug, setRoleSlug] = useState("accountant");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const { data: members, isLoading } = useQuery({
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
      setNotice("Team member added to workspace.");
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
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Team & Role-Based Access Control"
        subtitle="Manage tenant members, enforce separation of duties, and inspect RBAC permission matrices"
        badge={
          <Badge variant="brand" dot>
            {members?.length ?? 0} members
          </Badge>
        }
      />

      {notice && <Alert tone="success">{notice}</Alert>}

      {hasPermission("tenant:manage_users") && (
        <Card>
          <CardHeader
            title="Add Team Member"
            subtitle="Invite an existing user or provision a new workspace user with a scoped role"
            icon={<UserPlus className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            {errorMsg && <Alert tone="error">{errorMsg}</Alert>}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 items-end">
              <Field label="Email">
                <Input
                  type="email"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder="Email address"
                />
              </Field>
              <Field label="Full Name">
                <Input
                  type="text"
                  value={fullName}
                  onChange={(e) => setFullName(e.target.value)}
                  placeholder="Full name (for new user)"
                />
              </Field>
              <Field label="Initial Password">
                <Input
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Initial password (min 8)"
                />
              </Field>
              <div className="flex gap-2 items-end">
                <Field label="Role" className="flex-1">
                  <Select
                    aria-label="Role"
                    value={roleSlug}
                    onChange={(e) => setRoleSlug(e.target.value)}
                  >
                    {roles
                      ?.filter((r) => r.slug !== "super_admin")
                      .map((r) => (
                        <option key={r.id} value={r.slug}>
                          {r.name}
                        </option>
                      ))}
                  </Select>
                </Field>
                <Button
                  loading={addMutation.isPending}
                  onClick={() =>
                    addMutation.mutate({
                      email,
                      full_name: fullName || undefined,
                      password: password || undefined,
                      role_slug: roleSlug,
                    })
                  }
                >
                  Add
                </Button>
              </div>
            </div>
          </CardBody>
        </Card>
      )}

      <DataTable<TenantMember>
        data={members ?? []}
        rowKey={(m) => m.id}
        loading={isLoading}
        searchPlaceholder="Search members by name, email, or role..."
        searchFilter={(m, q) =>
          `${m.full_name} ${m.email} ${m.role_name} ${m.status}`.toLowerCase().includes(q)
        }
        emptyIcon={<Users className="w-5 h-5" />}
        emptyTitle="No team members found"
        columns={[
          {
            key: "name",
            header: "Name",
            sortValue: (m) => m.full_name,
            render: (m) => (
              <span className="font-medium text-[var(--text-primary)]">{m.full_name}</span>
            ),
          },
          {
            key: "email",
            header: "Email",
            sortValue: (m) => m.email,
            render: (m) => <span className="text-[var(--text-secondary)]">{m.email}</span>,
          },
          {
            key: "role",
            header: "Role",
            sortValue: (m) => m.role_name,
            render: (m) => <Badge variant="brand">{m.role_name}</Badge>,
          },
          {
            key: "status",
            header: "Status",
            sortValue: (m) => m.status,
            render: (m) => (
              <Badge variant={statusBadgeVariant(m.status)} dot>
                {m.status}
              </Badge>
            ),
          },
        ]}
      />

      {roles && (
        <Card>
          <CardHeader
            title="System Roles & Permissions"
            subtitle="Granular permission scopes enforced across REST API, web UI, and MCP tools"
            icon={<Shield className="w-4 h-4" />}
          />
          <div className="divide-y divide-[var(--border-subtle)]">
            {roles.map((r) => (
              <div key={r.id} className="p-5 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="font-semibold text-sm text-[var(--text-primary)]">{r.name}</div>
                  <Badge variant="neutral">
                    <span className="font-mono text-[11px]">{r.slug}</span>
                  </Badge>
                </div>
                <p className="text-xs text-[var(--text-secondary)]">{r.description}</p>
                <div className="flex flex-wrap gap-1.5">
                  {r.permissions.map((p) => (
                    <span
                      key={p}
                      className="px-2 py-0.5 rounded-md bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[var(--text-secondary)] font-mono text-[11px]"
                    >
                      {p}
                    </span>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}
