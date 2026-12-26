# UI Design System & Theme Architecture

LedgerAI uses a centralized, token-driven React + Tailwind CSS design system (`frontend/src/components/ui/`) inspired by Stripe, Linear, and modern financial control planes.

## 1. Design Tokens & Themes (`src/index.css`, `tailwind.config.js`, `src/hooks/useTheme.tsx`)

- **Light & Dark Themes**: Controlled via `ThemeProvider` (`ledgerai_theme` in `localStorage`) toggling `html.dark` (`darkMode: "class"`).
- **Surface Hierarchy**:
  - `--bg-canvas`: `#f7f9fc` (light) / `#090b10` (dark)
  - `--bg-surface`: `#ffffff` (light) / `#11141d` (dark)
  - `--border-subtle`: `#e2e8f0` (light) / `rgba(255,255,255,0.08)` (dark)
- **Typography**: `Inter` for interface hierarchy and `JetBrains Mono` with `font-variant-numeric: tabular-nums` for aligned financial amounts, codes, and ledger balances.

## 2. Shared UI Primitives (`frontend/src/components/ui/`)

| Component | Purpose |
| :--- | :--- |
| `PageHeader` | Consistent page titles, subtitles, status badges, and right-aligned action slots |
| `Card`, `CardHeader`, `CardBody`, `StatCard` | Elevation surfaces and KPI cards with semantic tones (`default`, `success`, `warning`, `danger`, `brand`) |
| `Button` | Unified `primary`, `secondary`, `outline`, `ghost`, and `danger` variants with loading states |
| `Badge` & `statusBadgeVariant` | Semantic status pills with optional indicator dots |
| `Tabs` | Accessible `underline` and `pills` tab strips |
| `Field`, `Input`, `Select`, `Textarea` | Standardized form inputs, labels, hints, and validation messages |
| `DataTable` | Sortable columns, search filter toolbar, client pagination, loading skeletons (`TableSkeleton`), and `EmptyState` |
| `Modal` | Accessible backdrop-blurred dialog supporting `Escape` close |
| `Alert` | Unified `success`, `error`, `warning`, and `info` banners |
| `FinancialBarChart`, `CompositionBar` | Responsive SVG charts and proportional composition bars for backend-calculated metrics |

## 3. Navigation & Command Shell (`src/layouts/AppShell.tsx`)

- Collapsible mobile/tablet drawer paired with a persistent desktop sidebar.
- Sticky frosted topbar (`backdrop-blur-md`) with tenant/company switcher, `+ Add Company` CTA, Light/Dark theme toggle, and `⌘K` Quick Jump Command Palette.
