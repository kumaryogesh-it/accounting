/**
 * Display-only regional formatting utilities.
 * Note: All monetary arithmetic is strictly performed by the Rust backend.
 */

export interface RegionalFormatOptions {
  decimalSeparator?: string;
  thousandsSeparator?: string;
  symbolPosition?: "before" | "after";
  dateFormat?: string;
}

export function formatDecimalString(
  rawAmount: string,
  currencyCode?: string,
  opts?: RegionalFormatOptions
): string {
  const trimmed = rawAmount.trim();
  const negative = trimmed.startsWith("-");
  const unsigned = negative ? trimmed.slice(1) : trimmed;
  const [intPart, fracPart = ""] = unsigned.split(".");

  const thousands = opts?.thousandsSeparator ?? ",";
  const decimal = opts?.decimalSeparator ?? ".";
  const groupedInt = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, thousands);

  const displayFrac = fracPart ? fracPart.slice(0, 2).padEnd(2, "0") : "00";
  const formattedNumber = `${negative ? "-" : ""}${groupedInt}${decimal}${displayFrac}`;

  if (!currencyCode) return formattedNumber;
  return opts?.symbolPosition === "after"
    ? `${formattedNumber} ${currencyCode}`
    : `${currencyCode} ${formattedNumber}`;
}

export function formatIsoDate(isoDate: string, dateFormat = "YYYY-MM-DD"): string {
  const parts = isoDate.slice(0, 10).split("-");
  if (parts.length !== 3) return isoDate;
  const [yyyy, mm, dd] = parts;
  if (dateFormat === "DD/MM/YYYY") return `${dd}/${mm}/${yyyy}`;
  if (dateFormat === "MM/DD/YYYY") return `${mm}/${dd}/${yyyy}`;
  return `${yyyy}-${mm}-${dd}`;
}
