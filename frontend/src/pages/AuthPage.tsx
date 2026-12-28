import { useState } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useNavigate } from "react-router-dom";
import { Bot, CheckCircle2, Lock, ShieldCheck, Sparkles } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { Alert, Button, Field, Input } from "../components/ui";

const loginSchema = z.object({
  email: z.string().email("Valid email required"),
  password: z.string().min(1, "Password is required"),
});

const registerSchema = z.object({
  full_name: z.string().min(2, "Full name must be at least 2 characters"),
  tenant_name: z.string().min(2, "Workspace name must be at least 2 characters"),
  email: z.string().email("Valid email required"),
  password: z.string().min(8, "Password must be at least 8 characters"),
});

type LoginForm = z.infer<typeof loginSchema>;
type RegisterForm = z.infer<typeof registerSchema>;

export function AuthPage() {
  const [mode, setMode] = useState<"login" | "register">("login");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [demoLoading, setDemoLoading] = useState(false);
  const { onAuthSuccess } = useAuth();
  const navigate = useNavigate();

  const loginForm = useForm<LoginForm>({ resolver: zodResolver(loginSchema) });
  const registerForm = useForm<RegisterForm>({ resolver: zodResolver(registerSchema) });

  const handleLogin = async (values: LoginForm) => {
    setErrorMsg(null);
    try {
      const res = await api.login(values);
      onAuthSuccess(res);
      navigate("/");
    } catch (err) {
      setErrorMsg(err instanceof ApiError ? err.message : "Authentication failed");
    }
  };

  const handleDemoLogin = async () => {
    if (demoLoading) return;
    setErrorMsg(null);
    setDemoLoading(true);
    try {
      const res = await api.login({
        email: "demo@ledgerai.io",
        password: "DemoPass123!",
      });
      onAuthSuccess(res);
      navigate("/", { replace: true });
    } catch (err) {
      setErrorMsg(err instanceof ApiError ? err.message : "Demo sign in failed");
    } finally {
      setDemoLoading(false);
    }
  };

  const handleRegister = async (values: RegisterForm) => {
    setErrorMsg(null);
    try {
      const res = await api.register(values);
      onAuthSuccess(res);
      navigate("/");
    } catch (err) {
      setErrorMsg(err instanceof ApiError ? err.message : "Registration failed");
    }
  };

  return (
    <div className="min-h-screen grid lg:grid-cols-2 bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      {/* Left Narrative Brand Panel */}
      <div className="hidden lg:flex flex-col justify-between p-12 bg-[#070a12] text-slate-100 relative overflow-hidden">
        <div className="absolute inset-0 bg-[radial-gradient(circle_at_top_right,rgba(84,105,212,0.28),transparent_55%)] pointer-events-none" />
        <div className="relative z-10 flex items-center gap-3">
          <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-brand-500 to-brand-700 text-white font-bold flex items-center justify-center shadow-lg">
            L
          </div>
          <div>
            <div className="font-semibold text-base tracking-tight">LedgerAI</div>
            <div className="text-xs text-slate-400">Global AI-First Accounting Engine</div>
          </div>
        </div>

        <div className="relative z-10 space-y-6 max-w-md">
          <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-brand-500/15 border border-brand-400/30 text-brand-300 text-xs font-medium">
            <Sparkles className="w-3.5 h-3.5" />
            Rust Core · Double-Entry Enforced
          </div>
          <h2 className="text-3xl font-semibold tracking-tight leading-tight text-white">
            Financial clarity for multi-company teams and autonomous AI agents.
          </h2>
          <p className="text-sm text-slate-400 leading-relaxed">
            Operate deterministic double-entry accounting, multi-currency FX, AP/AR subledgers,
            bank reconciliation, financial statements, and external Xero / QuickBooks / DATEV connectors
            through one unified control plane.
          </p>

          <div className="space-y-3 pt-2 text-xs text-slate-300">
            <div className="flex items-center gap-2.5">
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
              Immutable posted journals &amp; exact decimal arithmetic
            </div>
            <div className="flex items-center gap-2.5">
              <Bot className="w-4 h-4 text-brand-400 shrink-0" />
              Scoped MCP server (Streamable HTTP + STDIO) with per-connector AI gates
            </div>
            <div className="flex items-center gap-2.5">
              <ShieldCheck className="w-4 h-4 text-sky-400 shrink-0" />
              Complete tenant isolation, RBAC, and cryptographic audit trails
            </div>
          </div>
        </div>

        <div className="relative z-10 text-xs text-slate-500 flex items-center gap-2">
          <Lock className="w-3.5 h-3.5" />
          Protected by Argon2id, JWT, and scoped MCP permissions
        </div>
      </div>

      {/* Right Authentication Form Panel */}
      <div className="flex items-center justify-center p-6 sm:p-10">
        <div className="w-full max-w-md bg-[var(--bg-surface)] rounded-2xl border border-[var(--border-subtle)] shadow-card p-8 animate-fade-up">
          <div className="mb-6">
            <div className="flex items-center gap-2.5 mb-2 lg:hidden">
              <div className="w-8 h-8 rounded-xl bg-brand-600 text-white font-bold flex items-center justify-center">
                L
              </div>
              <h1 className="text-lg font-bold text-[var(--text-primary)]">LedgerAI Accounting</h1>
            </div>
            <h1 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
              {mode === "login" ? "Welcome back" : "Create your workspace"}
            </h1>
            <p className="text-xs text-[var(--text-secondary)] mt-1">
              API-First, MCP-Native Multi-Tenant Financial Platform
            </p>
          </div>

          <div className="flex rounded-xl bg-slate-100 dark:bg-white/[0.06] p-1 mb-6 border border-[var(--border-subtle)]">
            <button
              type="button"
              onClick={() => {
                setMode("login");
                setErrorMsg(null);
              }}
              className={`flex-1 py-2 text-xs font-semibold rounded-lg transition-all ${
                mode === "login"
                  ? "bg-[var(--bg-surface)] shadow-sm text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)]"
              }`}
            >
              Sign In
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("register");
                setErrorMsg(null);
              }}
              className={`flex-1 py-2 text-xs font-semibold rounded-lg transition-all ${
                mode === "register"
                  ? "bg-[var(--bg-surface)] shadow-sm text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)]"
              }`}
            >
              Create Workspace
            </button>
          </div>

          {errorMsg && (
            <div className="mb-4">
              <Alert tone="error">{errorMsg}</Alert>
            </div>
          )}

          {mode === "login" ? (
            <form onSubmit={loginForm.handleSubmit(handleLogin)} className="space-y-4">
              <Field label="Email" error={loginForm.formState.errors.email?.message}>
                <Input
                  type="email"
                  {...loginForm.register("email")}
                  placeholder="finance@company.com"
                />
              </Field>

              <Field label="Password" error={loginForm.formState.errors.password?.message}>
                <Input type="password" {...loginForm.register("password")} />
              </Field>

              <Button
                type="submit"
                loading={loginForm.formState.isSubmitting}
                className="w-full"
                size="lg"
              >
                {loginForm.formState.isSubmitting ? "Signing in..." : "Sign In"}
              </Button>

              <div className="pt-3 border-t border-[var(--border-subtle)] space-y-2">
                <Button
                  type="button"
                  variant="outline"
                  loading={demoLoading}
                  disabled={demoLoading || loginForm.formState.isSubmitting}
                  onClick={() => void handleDemoLogin()}
                  className="w-full"
                  size="md"
                >
                  Explore Shared Demo Company
                </Button>
                <p className="text-[11px] text-center text-[var(--text-muted)]">
                  Or create your own workspace — the seeded Demo Company is automatically assigned
                  to every user.
                </p>
              </div>
            </form>
          ) : (
            <form onSubmit={registerForm.handleSubmit(handleRegister)} className="space-y-4">
              <Field
                label="Full Name"
                error={registerForm.formState.errors.full_name?.message}
              >
                <Input
                  type="text"
                  {...registerForm.register("full_name")}
                  placeholder="Alex Morgan"
                />
              </Field>

              <Field
                label="Tenant / Workspace Name"
                error={registerForm.formState.errors.tenant_name?.message}
              >
                <Input
                  type="text"
                  {...registerForm.register("tenant_name")}
                  placeholder="Acme Global Holdings"
                />
              </Field>

              <Field label="Email" error={registerForm.formState.errors.email?.message}>
                <Input
                  type="email"
                  {...registerForm.register("email")}
                  placeholder="alex@acme.com"
                />
              </Field>

              <Field
                label="Password"
                error={registerForm.formState.errors.password?.message}
              >
                <Input
                  type="password"
                  {...registerForm.register("password")}
                  placeholder="Minimum 8 characters"
                />
              </Field>

              <Button
                type="submit"
                loading={registerForm.formState.isSubmitting}
                className="w-full"
                size="lg"
              >
                {registerForm.formState.isSubmitting
                  ? "Creating workspace..."
                  : "Create Workspace"}
              </Button>
            </form>
          )}
        </div>
      </div>
    </div>
  );
}
