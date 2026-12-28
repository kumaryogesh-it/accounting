import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { ThemeProvider, useTheme } from "../../hooks/useTheme";
import {
  Badge,
  Button,
  Checkbox,
  ConfirmDialog,
  DataTable,
  Modal,
  NoActiveOrgCard,
  SearchInput,
  StatCard,
  Table,
  TableContainer,
  Tbody,
  Td,
  Th,
  Thead,
  Tr,
  buttonClasses,
  statusBadgeVariant,
} from "./index";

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

  it("renders ConfirmDialog, Table primitives, SearchInput, Checkbox, and NoActiveOrgCard cleanly", () => {
    const onConfirm = vi.fn();
    render(
      <MemoryRouter>
        <div>
          <SearchInput placeholder="Search ledger..." />
          <Checkbox id="chk1" label="Require approval" />
          <NoActiveOrgCard />
          <TableContainer>
            <Table>
              <Thead>
                <Tr>
                  <Th>Account</Th>
                </Tr>
              </Thead>
              <Tbody>
                <Tr>
                  <Td>1000 Cash</Td>
                </Tr>
              </Tbody>
            </Table>
          </TableContainer>
          <ConfirmDialog
            open
            title="Archive Entity"
            message="Confirm archiving?"
            confirmLabel="Archive"
            onClose={vi.fn()}
            onConfirm={onConfirm}
          />
        </div>
      </MemoryRouter>
    );

    expect(screen.getByPlaceholderText("Search ledger...")).toBeInTheDocument();
    expect(screen.getByLabelText("Require approval")).toBeInTheDocument();
    expect(screen.getByText("No Active Company Selected")).toBeInTheDocument();
    expect(screen.getByText("1000 Cash")).toBeInTheDocument();
    expect(statusBadgeVariant("posted")).toBe("success");
    expect(statusBadgeVariant("locked")).toBe("neutral");
    expect(buttonClasses("primary", "sm")).toContain("bg-brand-600");
    fireEvent.click(screen.getByRole("button", { name: "Archive" }));
    expect(onConfirm).toHaveBeenCalled();
  });
});
