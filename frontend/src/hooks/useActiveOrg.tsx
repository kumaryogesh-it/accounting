import React, { createContext, useContext, useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "../services/api";
import { useAuth } from "./useAuth";
import type { Organization, PaginatedResponse } from "../types/api";

interface ActiveOrgContextValue {
  organizations: Organization[];
  activeOrg: Organization | null;
  activeOrgId: string | null;
  isLoading: boolean;
  setActiveOrgId: (id: string) => void;
  activateNewOrganization: (org: Organization) => void;
}

const ActiveOrgContext = createContext<ActiveOrgContextValue | undefined>(undefined);
const STORAGE_KEY = "accounting_active_org_id";

export function ActiveOrgProvider({ children }: { children: React.ReactNode }) {
  const { me, hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const tenantId = me?.tenant.id ?? null;
  const [selectedId, setSelectedId] = useState<string | null>(() =>
    localStorage.getItem(STORAGE_KEY)
  );

  useEffect(() => {
    setSelectedId(tenantId ? localStorage.getItem(STORAGE_KEY) : null);
  }, [tenantId]);

  const { data, isLoading, isFetching } = useQuery({
    queryKey: ["organizations", tenantId, { status: "active" }],
    queryFn: () => api.listAllOrganizations({ status: "active" }),
    enabled: Boolean(me) && hasPermission("organization:list"),
  });

  const organizations = data?.items ?? [];
  const activeOrg =
    organizations.find((o) => o.id === selectedId) ?? organizations[0] ?? null;

  useEffect(() => {
    if (isFetching) return;
    if (activeOrg && activeOrg.id !== selectedId) {
      setSelectedId(activeOrg.id);
      localStorage.setItem(STORAGE_KEY, activeOrg.id);
    } else if (!activeOrg && selectedId) {
      setSelectedId(null);
      localStorage.removeItem(STORAGE_KEY);
    }
  }, [activeOrg, selectedId, isFetching]);

  const setActiveOrgId = (id: string) => {
    setSelectedId(id);
    localStorage.setItem(STORAGE_KEY, id);
  };

  const activateNewOrganization = (org: Organization) => {
    queryClient.setQueryData<PaginatedResponse<Organization>>(
      ["organizations", tenantId, { status: "active" }],
      (prev) => {
        const existing = prev?.items ?? [];
        const existed = existing.some((item) => item.id === org.id);
        const deduped = [org, ...existing.filter((item) => item.id !== org.id)];
        return {
          items: deduped,
          page: prev?.page ?? 1,
          per_page: prev?.per_page ?? Math.max(deduped.length, 100),
          total: existed
            ? Math.max(prev?.total ?? deduped.length, deduped.length)
            : (prev?.total ?? existing.length) + 1,
        };
      }
    );
    setActiveOrgId(org.id);
  };

  return (
    <ActiveOrgContext.Provider
      value={{
        organizations,
        activeOrg,
        activeOrgId: activeOrg?.id ?? null,
        isLoading,
        setActiveOrgId,
        activateNewOrganization,
      }}
    >
      {children}
    </ActiveOrgContext.Provider>
  );
}

export function useActiveOrg() {
  const ctx = useContext(ActiveOrgContext);
  if (!ctx) throw new Error("useActiveOrg must be used within ActiveOrgProvider");
  return ctx;
}

export function useOptionalActiveOrg() {
  return useContext(ActiveOrgContext);
}
