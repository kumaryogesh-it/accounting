import React from "react";
import { AlertTriangle, RotateCw } from "lucide-react";
import { reportClientError } from "../services/api";
import { Alert, Button, Card, CardBody } from "./ui";

interface State {
  hasError: boolean;
  errorMessage: string;
}

export class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  State
> {
  state: State = { hasError: false, errorMessage: "" };

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, errorMessage: error.message };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    reportClientError({
      severity: "critical",
      source: "frontend",
      error_code: "REACT_RENDER_ERROR",
      path: window.location.pathname,
      message: error.message,
      details: {
        stack: error.stack ?? null,
        componentStack: info.componentStack ?? null,
      },
    });
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="min-h-screen flex items-center justify-center bg-[var(--bg-canvas)] text-[var(--text-primary)] p-6">
          <Card className="max-w-md w-full border-rose-200 dark:border-rose-500/30">
            <CardBody className="space-y-4">
              <div className="flex items-center gap-2.5 text-rose-600 dark:text-rose-400">
                <div className="w-9 h-9 rounded-xl bg-rose-50 dark:bg-rose-500/15 flex items-center justify-center">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div>
                  <h2 className="text-base font-semibold text-[var(--text-primary)]">
                    Something went wrong
                  </h2>
                  <p className="text-xs text-[var(--text-muted)]">
                    Error logged for diagnostic review
                  </p>
                </div>
              </div>
              <Alert tone="error">{this.state.errorMessage || "Unexpected UI render error"}</Alert>
              <div className="flex justify-end">
                <Button
                  icon={<RotateCw className="w-3.5 h-3.5" />}
                  onClick={() => window.location.reload()}
                >
                  Reload Application
                </Button>
              </div>
            </CardBody>
          </Card>
        </div>
      );
    }
    return this.props.children;
  }
}
