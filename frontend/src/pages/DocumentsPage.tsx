import { useState, type ChangeEvent } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import {
  CheckCircle2,
  FileScan,
  FileText,
  RefreshCw,
  Save,
  Send,
  Upload,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatCard,
  statusBadgeVariant,
} from "../components/ui";
import type { DocumentDetail, DocumentRecord, ExtractedLineItem } from "../types/api";

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      const b64 = result.includes(",") ? result.split(",")[1] : result;
      resolve(b64);
    };
    reader.onerror = () => reject(new Error("Failed to read file bytes"));
    reader.readAsDataURL(file);
  });
}

export function DocumentsPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const navigate = useNavigate();

  const [categoryFilter, setCategoryFilter] = useState("");
  const [selectedDetail, setSelectedDetail] = useState<DocumentDetail | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Editable extraction fields state
  const [matchedSupplierId, setMatchedSupplierId] = useState("");
  const [supplierName, setSupplierName] = useState("");
  const [supplierTaxId, setSupplierTaxId] = useState("");
  const [invoiceNumber, setInvoiceNumber] = useState("");
  const [issueDate, setIssueDate] = useState("");
  const [dueDate, setDueDate] = useState("");
  const [currencyCode, setCurrencyCode] = useState("USD");
  const [subtotal, setSubtotal] = useState("");
  const [taxTotal, setTaxTotal] = useState("");
  const [totalAmount, setTotalAmount] = useState("");
  const [lineItems, setLineItems] = useState<ExtractedLineItem[]>([]);

  // Push-to-Bill options
  const [expenseAccountId, setExpenseAccountId] = useState("");
  const [taxCodeId, setTaxCodeId] = useState("");

  const { data: documents, isLoading } = useQuery({
    queryKey: ["documents", activeOrgId, categoryFilter],
    queryFn: () =>
      api.listDocuments(activeOrgId!, {
        category: categoryFilter || undefined,
      }),
    enabled: Boolean(activeOrgId) && hasPermission("document:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", activeOrgId],
    queryFn: () => api.listSuppliers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && hasPermission("supplier:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId],
    queryFn: () => api.listAccounts(activeOrgId!, { per_page: 200 }),
    enabled: Boolean(activeOrgId),
  });

  const { data: taxCodes } = useQuery({
    queryKey: ["tax-codes", activeOrgId],
    queryFn: () => api.listTaxCodes(activeOrgId!, { active_only: true }),
    enabled: Boolean(activeOrgId) && hasPermission("tax:read"),
  });

  const expenseAccounts = (accounts?.items ?? []).filter(
    (a) =>
      a.is_active &&
      (a.account_type === "expenses" ||
        a.account_type === "cost_of_goods_sold" ||
        a.account_type === "other_expenses" ||
        a.account_type === "assets")
  );
  const defaultExpId =
    expenseAccounts.find((a) => a.code === "6030")?.id ?? expenseAccounts[0]?.id ?? "";

  const hydrateDetail = (d: DocumentDetail) => {
    setSelectedDetail(d);
    const ext = d.extraction;
    setMatchedSupplierId(ext?.matched_supplier_id ?? "");
    setSupplierName(ext?.supplier_name ?? "");
    setSupplierTaxId(ext?.supplier_tax_id ?? "");
    setInvoiceNumber(ext?.invoice_number ?? "");
    setIssueDate(ext?.issue_date ?? "2026-12-26");
    setDueDate(ext?.due_date ?? "2027-01-25");
    setCurrencyCode(ext?.currency_code ?? activeOrg?.functional_currency ?? "USD");
    setSubtotal(ext?.subtotal ?? "");
    setTaxTotal(ext?.tax_total ?? "0.00");
    setTotalAmount(ext?.total_amount ?? "");
    setLineItems(ext?.line_items_json ?? []);
  };

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["documents", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["suppliers", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ap-aging", activeOrgId] });
  };

  const uploadMut = useMutation({
    mutationFn: (payload: {
      file_name: string;
      mime_type?: string;
      content_base64: string;
      category?: string;
    }) =>
      api.uploadDocument(activeOrgId!, {
        ...payload,
        auto_process: true,
      }),
    onSuccess: (res) => {
      invalidate();
      hydrateDetail(res);
      setNotice(
        `Uploaded & OCR-extracted '${res.document.file_name}' (${res.document.ocr_engine ?? "parser"}).`
      );
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "OCR upload failed"),
  });

  const reprocessMut = useMutation({
    mutationFn: (docId: string) => api.processDocumentOcr(activeOrgId!, docId),
    onSuccess: (res) => {
      invalidate();
      hydrateDetail(res);
      setNotice(`Re-ran OCR extraction via ${res.document.ocr_engine ?? "engine"}.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Re-process failed"),
  });

  const saveCorrectionMut = useMutation({
    mutationFn: () =>
      api.correctDocumentExtraction(activeOrgId!, selectedDetail!.document.id, {
        matched_supplier_id: matchedSupplierId || null,
        supplier_name: supplierName.trim() || undefined,
        supplier_tax_id: supplierTaxId.trim() || undefined,
        invoice_number: invoiceNumber.trim() || undefined,
        issue_date: issueDate || undefined,
        due_date: dueDate || undefined,
        currency_code: currencyCode.trim() || undefined,
        subtotal: subtotal || undefined,
        tax_total: taxTotal || undefined,
        total_amount: totalAmount || undefined,
        line_items: lineItems,
      }),
    onSuccess: (res) => {
      invalidate();
      hydrateDetail(res);
      setNotice("Saved reviewed extraction fields.");
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to save fields"),
  });

  const pushBillMut = useMutation({
    mutationFn: () =>
      api.createBillFromDocument(activeOrgId!, selectedDetail!.document.id, {
        supplier_id: matchedSupplierId || undefined,
        expense_account_id: expenseAccountId || defaultExpId || undefined,
        tax_code_id: taxCodeId || undefined,
        auto_create_supplier: true,
      }),
    onSuccess: async (bill) => {
      invalidate();
      const refreshed = await api.getDocument(activeOrgId!, selectedDetail!.document.id);
      hydrateDetail(refreshed);
      setNotice(`Draft Bill ${bill.bill_number} pushed into Accounts Payable (${bill.total_amount} ${bill.currency_code}).`);
      setErrorMsg(null);
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to push bill into AP"),
  });

  const handleFileInput = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file || !activeOrgId) return;
    try {
      const b64 = await fileToBase64(file);
      uploadMut.mutate({
        file_name: file.name,
        mime_type: file.type || undefined,
        content_base64: b64,
        category: "supplier_invoice",
      });
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Could not read file");
    } finally {
      e.target.value = "";
    }
  };

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to upload vendor bills for OCR reading.
        </CardBody>
      </Card>
    );
  }

  const docs = documents ?? [];
  const extractedCount = docs.filter(
    (d) => d.ocr_status === "extracted" || d.ocr_status === "reviewed"
  ).length;
  const convertedCount = docs.filter((d) => d.ocr_status === "converted_to_bill").length;

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Documents & Bill OCR Reader"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? "USD"
        }) — Upload supplier PDFs, receipt scans, or invoice files to extract fields via OCR and push draft bills into AP`}
        actions={
          hasPermission("document:upload") && (
            <label className="inline-flex items-center gap-2 h-9 px-3.5 rounded-lg bg-brand-600 text-white hover:bg-brand-700 text-sm font-medium cursor-pointer shadow-sm">
              <Upload className="w-4 h-4" />
              <span>{uploadMut.isPending ? "Scanning OCR..." : "Upload Bill / Invoice"}</span>
              <input
                type="file"
                className="hidden"
                accept=".pdf,.png,.jpg,.jpeg,.webp,.tif,.tiff,.txt,.csv,.json"
                onChange={handleFileInput}
                disabled={uploadMut.isPending}
              />
            </label>
          )
        }
      />

      {notice && (
        <Alert
          tone="success"
          action={
            <div className="flex gap-2">
              {selectedDetail?.document.linked_bill_id && (
                <Button size="sm" variant="primary" onClick={() => navigate("/payables")}>
                  Open Accounts Payable
                </Button>
              )}
              <Button size="sm" variant="ghost" onClick={() => setNotice(null)}>
                Dismiss
              </Button>
            </div>
          }
        >
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert
          tone="error"
          action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}
        >
          {errorMsg}
        </Alert>
      )}

      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        <StatCard label="Uploaded Files" value={`${docs.length}`} />
        <StatCard label="Ready for Review" tone="warning" value={`${extractedCount}`} />
        <StatCard label="Pushed to Bills (AP)" tone="success" value={`${convertedCount}`} />
        <StatCard
          label="Duplicate Alerts"
          tone={docs.some((d) => d.duplicate_bill_id) ? "danger" : "default"}
          value={`${docs.filter((d) => d.duplicate_bill_id).length}`}
        />
      </div>

      <Card>
        <CardHeader
          title="OCR Document Inbox"
          subtitle="Supports PDF invoices, PNG/JPEG/TIFF scans (Apple Vision / Tesseract), CSV, TXT, and JSON e-invoices"
          icon={<FileScan className="w-4 h-4" />}
          action={
            <Select value={categoryFilter} onChange={(e) => setCategoryFilter(e.target.value)}>
              <option value="">All Categories</option>
              <option value="supplier_invoice">Supplier Invoices</option>
              <option value="purchase_receipt">Purchase Receipts</option>
              <option value="other">Other</option>
            </Select>
          }
        />
        <CardBody>
          <DataTable<DocumentRecord>
            loading={isLoading}
            data={docs}
            rowKey={(d) => d.id}
            onRowClick={async (d) => {
              const detail = await api.getDocument(activeOrgId, d.id);
              hydrateDetail(detail);
            }}
            emptyTitle="No scanned bills yet"
            emptyDescription="Upload a vendor PDF, image scan (PNG/JPG), or text invoice above to extract supplier, tax, dates, and push directly into Accounts Payable."
            columns={[
              {
                key: "file",
                header: "File",
                render: (d) => (
                  <div>
                    <div className="font-medium text-[var(--text-primary)]">{d.file_name}</div>
                    <div className="text-[11px] font-mono text-[var(--text-muted)]">
                      {d.ocr_engine ?? d.mime_type}
                    </div>
                  </div>
                ),
              },
              {
                key: "conf",
                header: "Confidence",
                align: "right",
                render: (d) =>
                  d.confidence_score ? (
                    <span className="font-mono text-xs">
                      {(Number(d.confidence_score) * 100).toFixed(0)}%
                    </span>
                  ) : (
                    "—"
                  ),
              },
              {
                key: "status",
                header: "OCR Status",
                render: (d) => (
                  <div className="flex items-center gap-1.5">
                    <Badge variant={statusBadgeVariant(d.ocr_status)}>{d.ocr_status}</Badge>
                    {d.duplicate_bill_id && <Badge variant="danger">Duplicate?</Badge>}
                  </div>
                ),
              },
              {
                key: "actions",
                header: "Bill Action",
                align: "right",
                render: (d) => (
                  <Button
                    size="sm"
                    variant={d.linked_bill_id ? "outline" : "primary"}
                    onClick={async (e) => {
                      e.stopPropagation();
                      const detail = await api.getDocument(activeOrgId, d.id);
                      hydrateDetail(detail);
                    }}
                  >
                    {d.linked_bill_id ? "View Bill Link" : "Review & Push Bill"}
                  </Button>
                ),
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal
        open={Boolean(selectedDetail)}
        onClose={() => setSelectedDetail(null)}
        title={selectedDetail ? `OCR Extraction — ${selectedDetail.document.file_name}` : ""}
        subtitle={
          selectedDetail
            ? `Engine: ${selectedDetail.document.ocr_engine ?? "pending"} · Status: ${selectedDetail.document.ocr_status}`
            : undefined
        }
        icon={<FileText className="w-4 h-4" />}
        maxWidth="max-w-5xl"
      >
        {selectedDetail && (
          <div className="space-y-5">
            {selectedDetail.extraction &&
              selectedDetail.extraction.validation_warnings.length > 0 && (
                <Alert tone="warning" title="Extraction & Duplicate Checks">
                  <ul className="list-disc pl-4 space-y-0.5 text-xs">
                    {selectedDetail.extraction.validation_warnings.map((w, i) => (
                      <li key={i}>{w}</li>
                    ))}
                  </ul>
                </Alert>
              )}

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
              <div className="space-y-3">
                <div className="text-xs font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Extracted Bill Fields (Editable)
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  <Field label="Matched Existing Supplier">
                    <Select
                      value={matchedSupplierId}
                      onChange={(e) => setMatchedSupplierId(e.target.value)}
                    >
                      <option value="">Auto-create supplier from extracted name</option>
                      {(suppliers?.items ?? []).map((s) => (
                        <option key={s.id} value={s.id}>
                          {s.name} ({s.code})
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label="Extracted Supplier Name">
                    <Input value={supplierName} onChange={(e) => setSupplierName(e.target.value)} />
                  </Field>
                  <Field label="Supplier Invoice #">
                    <Input value={invoiceNumber} onChange={(e) => setInvoiceNumber(e.target.value)} />
                  </Field>
                  <Field label="Supplier Tax ID">
                    <Input value={supplierTaxId} onChange={(e) => setSupplierTaxId(e.target.value)} />
                  </Field>
                  <Field label="Issue Date">
                    <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
                  </Field>
                  <Field label="Due Date">
                    <Input type="date" value={dueDate} onChange={(e) => setDueDate(e.target.value)} />
                  </Field>
                  <Field label="Currency">
                    <Input value={currencyCode} onChange={(e) => setCurrencyCode(e.target.value)} />
                  </Field>
                  <Field label="Total Amount">
                    <Input value={totalAmount} onChange={(e) => setTotalAmount(e.target.value)} />
                  </Field>
                </div>

                <div className="grid grid-cols-2 gap-3 pt-1">
                  <Field label="Target Expense Account">
                    <Select
                      value={expenseAccountId || defaultExpId}
                      onChange={(e) => setExpenseAccountId(e.target.value)}
                    >
                      {expenseAccounts.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label="Country Tax Code (optional)">
                    <Select value={taxCodeId} onChange={(e) => setTaxCodeId(e.target.value)}>
                      <option value="">Use extracted tax %</option>
                      {(taxCodes ?? []).map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.code} ({t.current_rate ?? "0"}%)
                        </option>
                      ))}
                    </Select>
                  </Field>
                </div>

                <div className="space-y-1.5 pt-2">
                  <div className="text-xs font-semibold text-[var(--text-muted)]">
                    Extracted Line Items ({lineItems.length})
                  </div>
                  <div className="border border-[var(--border-subtle)] rounded-lg divide-y divide-[var(--border-subtle)] max-h-40 overflow-y-auto">
                    {lineItems.map((l, idx) => (
                      <div key={idx} className="px-3 py-2 text-xs flex justify-between gap-2">
                        <span>{l.description}</span>
                        <span className="font-mono shrink-0">
                          {l.quantity} × {l.unit_price} ({l.tax_rate}% tax) ={" "}
                          <strong>{l.line_total}</strong>
                        </span>
                      </div>
                    ))}
                    {lineItems.length === 0 && (
                      <div className="px-3 py-3 text-xs text-[var(--text-muted)]">
                        No itemized lines extracted.
                      </div>
                    )}
                  </div>
                </div>
              </div>

              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Raw OCR Extracted Text
                  </span>
                  {hasPermission("document:process") && (
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={<RefreshCw className="w-3 h-3" />}
                      loading={reprocessMut.isPending}
                      onClick={() => reprocessMut.mutate(selectedDetail.document.id)}
                    >
                      Re-run OCR
                    </Button>
                  )}
                </div>
                <pre className="p-3 rounded-xl border border-[var(--border-subtle)] bg-slate-50/70 dark:bg-white/[0.02] text-xs font-mono whitespace-pre-wrap max-h-80 overflow-y-auto text-[var(--text-secondary)]">
                  {selectedDetail.document.extracted_text || "(No text extracted yet)"}
                </pre>
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 pt-3 border-t border-[var(--border-subtle)]">
              <div className="flex gap-2">
                {!selectedDetail.document.linked_bill_id && hasPermission("document:process") && (
                  <Button
                    variant="outline"
                    icon={<Save className="w-3.5 h-3.5" />}
                    loading={saveCorrectionMut.isPending}
                    onClick={() => saveCorrectionMut.mutate()}
                  >
                    Save Corrections
                  </Button>
                )}
              </div>

              <div className="flex gap-2">
                <Button variant="ghost" onClick={() => setSelectedDetail(null)}>
                  Close
                </Button>
                {selectedDetail.document.linked_bill_id ? (
                  <Button
                    icon={<CheckCircle2 className="w-3.5 h-3.5" />}
                    onClick={() => {
                      setSelectedDetail(null);
                      navigate("/payables");
                    }}
                  >
                    Bill Created — Open Accounts Payable
                  </Button>
                ) : (
                  hasPermission("document:manage") && (
                    <Button
                      icon={<Send className="w-3.5 h-3.5" />}
                      loading={pushBillMut.isPending}
                      onClick={() => pushBillMut.mutate()}
                    >
                      Push Bill to AP (Draft)
                    </Button>
                  )
                )}
              </div>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}
export default DocumentsPage;
