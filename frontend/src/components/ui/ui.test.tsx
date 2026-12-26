import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ThemeProvider, useTheme } from "../../hooks/useTheme";
import { Badge, Button, DataTable, Modal, StatCard } from "./index";

function ThemeHarness() {
  const { theme, toggleTheme } = useTheme();
  return (
    <Button onClick={toggleTheme} aria-label="Switch Theme">
      Mode: {theme}
    </Button>
  );
}

describe("Centralized UI Design System", () => {
  it("toggles between light and dark themes and updates html.dark class", () => {
    localStorage.removeItem("ledgerai_theme");
    render(
      <ThemeProvider>
        <ThemeHarness />
      </ThemeProvider>
    );

    const btn = screen.getByRole("button", { name: "Switch Theme" });
    expect(btn.textContent).toContain("light");
    expect(document.documentElement.classList.contains("dark")).toBe(false);

    fireEvent.click(btn);
    expect(btn.textContent).toContain("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
  });

  it("renders DataTable with filtering, sorting, and row interaction", () => {
    const onRowClick = vi.fn();
    render(
      <DataTable
        data={[
          { id: "1", code: "4000", name: "Consulting Revenue", amount: 12000 },
          { id: "2", code: "1000", name: "Cash Operating", amount: 50000 },
        ]}
        rowKey={(r) => r.id}
        searchFilter={(r, q) => r.name.toLowerCase().includes(q)}
        onRowClick={onRowClick}
        columns={[
          { key: "code", header: "Code", sortValue: (r) => r.code, render: (r) => r.code },
          { key: "name", header: "Name", sortValue: (r) => r.name, render: (r) => r.name },
          {
            key: "amount",
            header: "Amount",
            align: "right",
            sortValue: (r) => r.amount,
            render: (r) => r.amount,
          },
        ]}
      />
    );

    fireEvent.click(screen.getByText("Code"));
    const searchInput = screen.getByPlaceholderText("Filter records...");
    fireEvent.change(searchInput, { target: { value: "Cash" } });

    expect(screen.getByText("Cash Operating")).toBeInTheDocument();
    expect(screen.queryByText("Consulting Revenue")).not.toBeInTheDocument();

    fireEvent.click(screen.getByText("Cash Operating"));
    expect(onRowClick).toHaveBeenCalledWith(expect.objectContaining({ code: "1000" }));
  });

  it("renders StatCard, Badge, and Modal cleanly", () => {
    const onClose = vi.fn();
    render(
      <div>
        <StatCard label="Net Profit" value="39,150.00 USD" tone="success" />
        <Badge variant="success" dot>
          Balanced
        </Badge>
        <Modal open title="Inspect Journal" onClose={onClose}>
          <div>Journal Body</div>
        </Modal>
      </div>
    );

    expect(screen.getByText("39,150.00 USD")).toBeInTheDocument();
    expect(screen.getByText("Balanced")).toBeInTheDocument();
    expect(screen.getByText("Journal Body")).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Close dialog"));
    expect(onClose).toHaveBeenCalled();
  });
});
