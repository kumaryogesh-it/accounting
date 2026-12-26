import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuditPage } from "./AuditPage";
import { api } from "../services/api";

describe("AuditPage", () => {
  it("renders audit events with MCP client badge and pagination summary", async () => {
    vi.spyOn(api, "listAuditLogs").mockResolvedValue({
      items: [
        {
          id: "a1",
          tenant_id: "t1",
          organization_id: "o1",
          user_id: "u1",
          action: "organization.created",
          resource_type: "organization",
          resource_id: "o1",
          previous_values: null,
          new_values: { code: "APEX-AE" },
          source_interface: "mcp_http",
          mcp_client_name: "Claude CFO Assistant",
          mcp_token_id: "tok1",
          created_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 25,
      total: 1,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuditPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("organization.created")).toBeInTheDocument();
    expect(screen.getByText("Claude CFO Assistant")).toBeInTheDocument();
    expect(screen.getByText("Page 1 of 1 (1 total events)")).toBeInTheDocument();
  });
});
