import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ar, en } from "./translations";
import { I18nProvider, useI18n } from "../hooks/useI18n";

function LocaleProbe() {
  const { locale, setLocale, t, isRtl } = useI18n();
  return (
    <div>
      <span data-testid="locale">{locale}</span>
      <span data-testid="rtl">{String(isRtl)}</span>
      <span data-testid="title">{t.dashboard.title}</span>
      <button onClick={() => setLocale("ar")}>Switch AR</button>
    </div>
  );
}

describe("Localization & RTL support", () => {
  it("keeps identical keys across EN and AR dictionaries", () => {
    expect(Object.keys(ar.nav).sort()).toEqual(Object.keys(en.nav).sort());
    expect(Object.keys(ar.dashboard).sort()).toEqual(Object.keys(en.dashboard).sort());
    expect(Object.keys(ar.organizations).sort()).toEqual(Object.keys(en.organizations).sort());
  });

  it("updates document dir and language when switching to Arabic", () => {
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
  });
});
