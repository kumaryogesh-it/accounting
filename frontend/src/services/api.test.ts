import { describe, expect, it, vi } from "vitest";
import {
  api,
  ApiError,
  clearStoredTokens,
  getStoredAccessToken,
  setStoredTokens,
} from "./api";

describe("API client", () => {
  it("manages access and refresh tokens in localStorage", () => {
    expect(getStoredAccessToken()).toBeNull();
    setStoredTokens("acc-123", "ref-456");
    expect(getStoredAccessToken()).toBe("acc-123");
    clearStoredTokens();
    expect(getStoredAccessToken()).toBeNull();
  });

  it("sends Bearer token and x-source-interface header and parses ApiError", async () => {
    setStoredTokens("jwt-xyz", "ref-xyz");
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 403,
      json: async () => ({
        error: { code: "FORBIDDEN", message: "Missing required permission" },
      }),
    });
    vi.stubGlobal("fetch", fetchMock);

    await expect(api.getTenant()).rejects.toEqual(
      expect.objectContaining({
        status: 403,
        code: "FORBIDDEN",
        message: "Missing required permission",
      })
    );

    const [, init] = fetchMock.mock.calls[0];
    const headers = init.headers as Headers;
    expect(headers.get("Authorization")).toBe("Bearer jwt-xyz");
    expect(headers.get("x-source-interface")).toBe("web");

    try {
      await api.getTenant();
    } catch (e) {
      expect(e).toBeInstanceOf(ApiError);
    }

    vi.unstubAllGlobals();
  });
});
