import React, { createContext, useContext } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  api,
  clearStoredTokens,
  getStoredAccessToken,
  setStoredTokens,
} from "../services/api";
import type { AuthResponse, MeResponse } from "../types/api";

interface AuthContextValue {
  me: MeResponse | null;
  isLoading: boolean;
  hasPermission: (perm: string) => boolean;
  onAuthSuccess: (res: AuthResponse) => void;
  logout: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | undefined>(undefined);

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const queryClient = useQueryClient();
  const hasToken = Boolean(getStoredAccessToken());

  const { data, isLoading } = useQuery({
    queryKey: ["auth", "me"],
    queryFn: api.me,
    enabled: hasToken,
    retry: false,
  });

  const onAuthSuccess = (res: AuthResponse) => {
    setStoredTokens(res.access_token, res.refresh_token);
    queryClient.setQueryData(["auth", "me"], {
      user: res.user,
      tenant: res.tenant,
      permissions: res.permissions,
      available_tenants: [
        {
          id: res.tenant.id,
          name: res.tenant.name,
          slug: res.tenant.slug,
          role_slug: "org_admin",
        },
      ],
    } satisfies MeResponse);
    queryClient.invalidateQueries({ queryKey: ["auth", "me"] });
  };

  const logout = async () => {
    await api.logout().catch(() => undefined);
    clearStoredTokens();
    queryClient.clear();
  };

  const hasPermission = (perm: string) => {
    if (!data) return false;
    return data.user.is_super_admin || data.permissions.includes(perm);
  };

  return (
    <AuthContext.Provider
      value={{
        me: hasToken ? data ?? null : null,
        isLoading: hasToken && isLoading,
        hasPermission,
        onAuthSuccess,
        logout,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

export function useAuth() {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth must be used within AuthProvider");
  return ctx;
}

export function useOptionalAuth() {
  return useContext(AuthContext) ?? null;
}
