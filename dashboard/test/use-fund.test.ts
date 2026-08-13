import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useFund } from "../lib/use-fund";

// Mock fetch globally
const mockFetch = vi.fn();
vi.stubGlobal("fetch", mockFetch);

beforeEach(() => {
  vi.clearAllMocks();
  process.env.NEXT_PUBLIC_API_URL = "http://localhost:3000";
});

describe("useFund", () => {
  it("returns initial state", () => {
    const { result } = renderHook(() => useFund());
    expect(result.current.isLoading).toBe(false);
    expect(result.current.requestId).toBeNull();
    expect(result.current.status).toBeNull();
    expect(result.current.error).toBeNull();
  });

  it("handles successful fund request", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      status: 202,
      json: () => Promise.resolve({ request_id: "test-id-123", status: "queued" }),
    });

    const { result } = renderHook(() => useFund());

    await act(async () => {
      await result.current.submitRequest({
        address: "GABC123",
        asset: { xlm: null },
      });
    });

    expect(result.current.requestId).toBe("test-id-123");
    expect(result.current.status).toBe("queued");
    expect(result.current.error).toBeNull();
  });

  it("handles rate limit response (429)", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: false,
      status: 429,
      headers: new Map([["retry-after", "60"]]),
      json: () => Promise.resolve({ error: "Rate limited", retry_after: 60 }),
    });

    const { result } = renderHook(() => useFund());

    await act(async () => {
      await result.current.submitRequest({
        address: "GABC123",
        asset: { xlm: null },
      });
    });

    expect(result.current.error).toBe("Rate limited");
    expect(result.current.retryAfter).toBe(60);
    expect(result.current.requestId).toBeNull();
  });

  it("handles network error", async () => {
    mockFetch.mockRejectedValueOnce(new Error("Network error"));

    const { result } = renderHook(() => useFund());

    await act(async () => {
      await result.current.submitRequest({
        address: "GABC123",
        asset: { xlm: null },
      });
    });

    expect(result.current.error).toBe("Network error");
    expect(result.current.requestId).toBeNull();
  });

  it("handles non-ok response", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: false,
      status: 500,
      json: () => Promise.resolve({ error: "Internal server error" }),
    });

    const { result } = renderHook(() => useFund());

    await act(async () => {
      await result.current.submitRequest({
        address: "GABC123",
        asset: { xlm: null },
      });
    });

    expect(result.current.error).toBe("Internal server error");
    expect(result.current.requestId).toBeNull();
  });

  it("resets state", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      status: 202,
      json: () => Promise.resolve({ request_id: "test-id", status: "queued" }),
    });

    const { result } = renderHook(() => useFund());

    await act(async () => {
      await result.current.submitRequest({
        address: "GABC123",
        asset: { xlm: null },
      });
    });

    expect(result.current.requestId).toBe("test-id");

    act(() => {
      result.current.reset();
    });

    expect(result.current.requestId).toBeNull();
    expect(result.current.status).toBeNull();
  });

  it("polls status", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      json: () => Promise.resolve({ status: "processing" }),
    });

    const { result } = renderHook(() => useFund());

    let status = null;
    await act(async () => {
      status = await result.current.pollStatus("test-id");
    });

    expect(status).toBe("processing");
    expect(mockFetch).toHaveBeenCalledWith("http://localhost:3000/status/test-id");
  });

  it("handles poll status network error", async () => {
    mockFetch.mockRejectedValueOnce(new Error("Network error"));

    const { result } = renderHook(() => useFund());

    let status = null;
    await act(async () => {
      status = await result.current.pollStatus("test-id");
    });

    expect(status).toBeNull();
  });
});
