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
      text: async () =>
        JSON.stringify({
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

  it("reports non-JSON 500 proxy errors to /api/v1/error-logs/client", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: false,
        status: 500,
        text: async () => "Internal Server Error",
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 201,
        text: async () => JSON.stringify({ id: "err-1" }),
      });
    vi.stubGlobal("fetch", fetchMock);

    await expect(api.getTenant()).rejects.toEqual(
      expect.objectContaining({
        status: 500,
        code: "HTTP_500",
        message: "Internal Server Error",
      })
    );

    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(fetchMock.mock.calls[1][0]).toContain("/api/v1/error-logs/client");

    vi.unstubAllGlobals();
  });

  it("transparently refreshes expired access token on 401 and retries once", async () => {
    setStoredTokens("expired-jwt", "valid-refresh");
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: false,
        status: 401,
        text: async () =>
          JSON.stringify({
            error: { code: "UNAUTHORIZED", message: "ExpiredSignature" },
          }),
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        text: async () =>
          JSON.stringify({
            access_token: "fresh-jwt",
            refresh_token: "rotated-refresh",
            token_type: "Bearer",
            expires_in: 900,
          }),
      })
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        text: async () => JSON.stringify({ id: "t1", name: "Acme", slug: "acme" }),
      });
    vi.stubGlobal("fetch", fetchMock);

    const tenant = await api.getTenant();
    expect(tenant.name).toBe("Acme");
    expect(getStoredAccessToken()).toBe("fresh-jwt");
    expect(localStorage.getItem("accounting_refresh_token")).toBe("rotated-refresh");
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(fetchMock.mock.calls[1][0]).toContain("/api/v1/auth/refresh");
    expect((fetchMock.mock.calls[2][1].headers as Headers).get("Authorization")).toBe(
      "Bearer fresh-jwt"
    );

    vi.unstubAllGlobals();
  });
});
