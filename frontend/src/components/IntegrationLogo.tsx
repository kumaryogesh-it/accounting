import React, { useState } from "react";

export interface ProviderLogoEntry {
  src: string;
  label: string;
}

export const PROVIDER_LOGOS: Record<string, ProviderLogoEntry> = {
  quickbooks_online: {
    src: "/logos/quickbooks_online.svg",
    label: "QuickBooks Online",
  },
  xero: {
    src: "/logos/xero.svg",
    label: "Xero",
  },
  datev: {
    src: "/logos/datev.svg",
    label: "DATEV",
  },
  zoho_books: {
    src: "/logos/zoho_books.svg",
    label: "Zoho Books",
  },
  sage: {
    src: "/logos/sage.svg",
    label: "Sage",
  },
  exact_online: {
    src: "/logos/exact_online.png",
    label: "Exact Online",
  },
  freshbooks: {
    src: "/logos/freshbooks.png",
    label: "FreshBooks",
  },
  wave: {
    src: "/logos/wave.png",
    label: "Wave Accounting",
  },
  dynamics_365: {
    src: "/logos/dynamics_365.png",
    label: "Microsoft Dynamics 365 Business Central",
  },
  odoo: {
    src: "/logos/odoo.svg",
    label: "Odoo",
  },
  sap_business_one: {
    src: "/logos/sap_business_one.svg",
    label: "SAP Business One",
  },
  sap_s4hana: {
    src: "/logos/sap_s4hana.svg",
    label: "SAP S/4HANA Cloud",
  },
  sap: {
    src: "/logos/sap_business_one.svg",
    label: "SAP ERP",
  },
  afas: {
    src: "/logos/afas.png",
    label: "AFAS Profit",
  },
  netsuite: {
    src: "/logos/netsuite.png",
    label: "Oracle NetSuite",
  },
  myob: {
    src: "/logos/myob.svg",
    label: "MYOB Business",
  },
  freeagent: {
    src: "/logos/freeagent.png",
    label: "FreeAgent",
  },
  tally_prime: {
    src: "/logos/tally_prime.png",
    label: "TallyPrime",
  },
};

function normalizeProviderKey(provider: string): string {
  return provider.trim().toLowerCase().replace(/[\s-]+/g, "_");
}

function getMonogram(label: string): string {
  const words = label
    .replace(/[^a-zA-Z0-9\s]/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length >= 2) {
    return (words[0][0] + words[1][0]).toUpperCase();
  }
  return (words[0] ?? "IN").slice(0, 2).toUpperCase();
}

export interface IntegrationLogoProps {
  provider: string;
  displayName?: string;
  size?: "sm" | "md" | "lg";
  className?: string;
}

const SIZE_CLASSES: Record<NonNullable<IntegrationLogoProps["size"]>, string> = {
  sm: "w-6 h-6 rounded-md p-0.5 text-[10px]",
  md: "w-9 h-9 rounded-lg p-1.5 text-xs",
  lg: "w-10 h-10 rounded-xl p-1.5 text-xs",
};

export const IntegrationLogo: React.FC<IntegrationLogoProps> = ({
  provider,
  displayName,
  size = "md",
  className = "",
}) => {
  const [failed, setFailed] = useState(false);
  const key = normalizeProviderKey(provider);
  const entry = PROVIDER_LOGOS[key];
  const label = displayName ?? entry?.label ?? provider;
  const sizeClass = SIZE_CLASSES[size];

  return (
    <span
      className={`inline-flex items-center justify-center shrink-0 overflow-hidden border border-slate-200/90 dark:border-white/20 shadow-xs ${sizeClass} ${className}`}
      style={{ backgroundColor: "#ffffff" }}
      title={label}
    >
      {entry && !failed ? (
        <img
          src={entry.src}
          alt={`${label} logo`}
          loading="lazy"
          decoding="async"
          onError={() => setFailed(true)}
          className="w-full h-full object-contain select-none"
        />
      ) : (
        <span
          aria-label={`${label} logo`}
          className="font-semibold tracking-tight select-none"
          style={{ color: "#334155" }}
        >
          {getMonogram(label)}
        </span>
      )}
    </span>
  );
};
