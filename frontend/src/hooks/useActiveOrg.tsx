import React, { createContext, useContext, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../services/api";
import { useAuth } from "./useAuth";
import type { Organization } from "../types/api";

interface ActiveOrgContextValue {
  organizations: Organization[];
  activeOrg: Organization | null;
  activeOrgId: string | null;
  setActiveOrgId: (id: string) => void;
}

const ActiveOrgContext = createContext<ActiveOrgContextValue | undefined>(undefined);
const STORAGE_KEY = "accounting_active_org_id";

export function ActiveOrgProvider({ children }: { children: React.ReactNode }) {
  const { me, hasPermission } = useAuth();
  const [selectedId, setSelectedId] = useState<string | null>(() =>
    localStorage.getItem(STORAGE_KEY)
  );

  const { data } = useQuery({
    queryKey: ["organizations", { status: "active" }],
    queryFn: () => api.listOrganizations({ status: "active" }),
    enabled: Boolean(me) && hasPermission("organization:list"),
  });

  const organizations = data?.items ?? [];
  const activeOrg =
    organizations.find((o) => o.id === selectedId) ?? organizations[0] ?? null;

  useEffect(() => {
    if (activeOrg && activeOrg.id !== selectedId) {
      setSelectedId(activeOrg.id);
      localStorage.setItem(STORAGE_KEY, activeOrg.id);
    }
  }, [activeOrg, selectedId]);

  const setActiveOrgId = (id: string) => {
    setSelectedId(id);
    localStorage.setItem(STORAGE_KEY, id);
  };

  return (
    <ActiveOrgContext.Provider
      value={{
        organizations,
        activeOrg,
        activeOrgId: activeOrg?.id ?? null,
        setActiveOrgId,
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
