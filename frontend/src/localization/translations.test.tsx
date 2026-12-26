import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { DICTIONARIES, SUPPORTED_LOCALES, en } from "./translations";
import { formatDecimalString, formatIsoDate } from "./format";
import { I18nProvider, useI18n } from "../hooks/useI18n";

function LocaleProbe() {
  const { locale, setLocale, t, isRtl } = useI18n();
  return (
    <div>
      <span data-testid="locale">{locale}</span>
      <span data-testid="rtl">{String(isRtl)}</span>
      <span data-testid="title">{t.dashboard.title}</span>
      <button onClick={() => setLocale("ar")}>Switch AR</button>
      <button onClick={() => setLocale("es")}>Switch ES</button>
      <button onClick={() => setLocale("fr")}>Switch FR</button>
      <button onClick={() => setLocale("hi")}>Switch HI</button>
    </div>
  );
}

describe("Localization, RTL & Regional Formatting", () => {
  it("keeps identical keys across all 5 supported languages", () => {
    const sections = ["nav", "dashboard", "organizations", "currencies"] as const;
    for (const loc of SUPPORTED_LOCALES) {
      const dict = DICTIONARIES[loc.code];
      for (const section of sections) {
        expect(Object.keys(dict[section]).sort()).toEqual(
          Object.keys(en[section]).sort()
        );
      }
    }
  });

  it("updates document dir and language across RTL (ar) and LTR (es/fr/hi) locales", () => {
    render(
      <I18nProvider>
        <LocaleProbe />
      </I18nProvider>
    );

    expect(screen.getByTestId("locale").textContent).toBe("en");
    expect(document.documentElement.dir).toBe("ltr");

    fireEvent.click(screen.getByText("Switch AR"));
    expect(screen.getByTestId("locale").textContent).toBe("ar");
    expect(screen.getByTestId("rtl").textContent).toBe("true");
    expect(document.documentElement.dir).toBe("rtl");

    fireEvent.click(screen.getByText("Switch ES"));
    expect(screen.getByTestId("locale").textContent).toBe("es");
    expect(screen.getByTestId("rtl").textContent).toBe("false");
    expect(document.documentElement.dir).toBe("ltr");

    fireEvent.click(screen.getByText("Switch HI"));
    expect(screen.getByTestId("locale").textContent).toBe("hi");
    expect(document.documentElement.lang).toBe("hi");
  });

  it("formats regional numbers, currency symbol placement, and dates", () => {
    expect(
      formatDecimalString("1234567.89", "EUR", {
        thousandsSeparator: " ",
        decimalSeparator: ",",
        symbolPosition: "after",
      })
    ).toBe("1 234 567,89 EUR");

    expect(formatIsoDate("2026-12-26", "DD/MM/YYYY")).toBe("26/12/2026");
    expect(formatIsoDate("2026-12-26", "MM/DD/YYYY")).toBe("12/26/2026");
  });
});
