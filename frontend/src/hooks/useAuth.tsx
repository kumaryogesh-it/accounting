import React, { createContext, useContext, useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  api,
  AUTH_CLEARED_EVENT,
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
  switchTenant: (tenantId: string) => Promise<void>;
  logout: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | undefined>(undefined);

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const queryClient = useQueryClient();
  const [hasToken, setHasToken] = useState<boolean>(() => Boolean(getStoredAccessToken()));
  const [fallbackMe, setFallbackMe] = useState<MeResponse | null>(null);

  useEffect(() => {
    const handleAuthCleared = () => {
      setFallbackMe(null);
      setHasToken(false);
      void queryClient.cancelQueries();
      queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== "auth" });
      queryClient.setQueryData(["auth", "me"], null);
    };
    window.addEventListener(AUTH_CLEARED_EVENT, handleAuthCleared);
    return () => window.removeEventListener(AUTH_CLEARED_EVENT, handleAuthCleared);
  }, [queryClient]);

  const { data, isLoading } = useQuery({
    queryKey: ["auth", "me"],
    queryFn: api.me,
    enabled: hasToken,
    retry: false,
  });

  const onAuthSuccess = (res: AuthResponse) => {
    const nextMe: MeResponse = {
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
    };
    localStorage.removeItem("accounting_active_org_id");
    setStoredTokens(res.access_token, res.refresh_token);
    queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== "auth" });
    setFallbackMe(nextMe);
    setHasToken(true);
    queryClient.setQueryData(["auth", "me"], nextMe);
    void queryClient.invalidateQueries({ queryKey: ["auth", "me"] });
  };

  const switchTenant = async (tenantId: string) => {
    const res = await api.switchTenant(tenantId);
    onAuthSuccess(res);
  };

  const logout = async () => {
    const refreshToken = localStorage.getItem("accounting_refresh_token");
    clearStoredTokens();
    localStorage.removeItem("accounting_active_org_id");
    setFallbackMe(null);
    setHasToken(false);
    void queryClient.cancelQueries();
    queryClient.clear();
    await api.logout(refreshToken).catch(() => undefined);
  };

  const effectiveMe = hasToken ? data ?? fallbackMe : null;

  const hasPermission = (perm: string) => {
    if (!effectiveMe) return false;
    return effectiveMe.user.is_super_admin || effectiveMe.permissions.includes(perm);
  };

  return (
    <AuthContext.Provider
      value={{
        me: effectiveMe,
        isLoading: hasToken && !effectiveMe && isLoading,
        hasPermission,
        onAuthSuccess,
        switchTenant,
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
