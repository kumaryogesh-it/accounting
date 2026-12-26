export const en = {
  appName: "LedgerAI",
  tagline: "AI-First Global Accounting Platform",
  nav: {
    dashboard: "Dashboard",
    organizations: "Organizations",
    accounts: "Chart of Accounts",
    periods: "Accounting Periods",
    journals: "Journal Entries",
    ledger: "Ledger & Trial Balance",
    team: "Team & Roles",
    mcp: "MCP & AI Agents",
    audit: "Audit Trail",
    errors: "Error Logs",
    logout: "Sign Out",
  },
  dashboard: {
    title: "Workspace Foundation",
    subtitle: "Multi-tenant accounting core & MCP-native control plane",
    activeOrgs: "Active Organizations",
    supportedCurrencies: "ISO 4217 Currencies",
    mcpTokens: "Active MCP Tokens",
    recentAudit: "Recent Audit Events",
  },
  organizations: {
    title: "Organizations",
    subtitle: "Manage legal entities, functional currencies, and accounting frameworks",
    createBtn: "New Organization",
    searchPlaceholder: "Search by name or code...",
    allStatuses: "All Statuses",
    active: "Active",
    archived: "Archived",
  },
};

export const ar = {
  appName: "ليدجر AI",
  tagline: "منصة المحاسبة العالمية المدعومة بالذكاء الاصطناعي",
  nav: {
    dashboard: "لوحة التحكم",
    organizations: "المنشآت",
    accounts: "دليل الحسابات",
    periods: "الفترات المحاسبية",
    journals: "قيود اليومية",
    ledger: "الأستاذ وميزان المراجعة",
    team: "الفريق والصلاحيات",
    mcp: "خادم MCP والوكلاء",
    audit: "سجل التدقيق",
    errors: "سجل الأخطاء",
    logout: "تسجيل الخروج",
  },
  dashboard: {
    title: "أساس مساحة العمل",
    subtitle: "نواة المحاسبة متعددة المستأجرين وواجهة MCP",
    activeOrgs: "المنشآت النشطة",
    supportedCurrencies: "العملات المدعومة ISO 4217",
    mcpTokens: "رموز MCP النشطة",
    recentAudit: "أحدث سجلات التدقيق",
  },
  organizations: {
    title: "المنشآت",
    subtitle: "إدارة الكيانات القانونية والعملات ومعايير المحاسبة",
    createBtn: "منشأة جديدة",
    searchPlaceholder: "البحث بالاسم أو الرمز...",
    allStatuses: "جميع الحالات",
    active: "نشط",
    archived: "مؤرشف",
  },
};

export type LocaleKey = "en" | "ar";
export type Translations = typeof en;
