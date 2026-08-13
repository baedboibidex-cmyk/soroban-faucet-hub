"use client";

import { useState, useCallback } from "react";
import type { FundRequest, FundResponse, ErrorResponse, RequestStatus } from "./api-types";

interface FundState {
  isLoading: boolean;
  requestId: string | null;
  status: RequestStatus | null;
  error: string | null;
  retryAfter: number | null;
}

export function useFund() {
  const [state, setState] = useState<FundState>({
    isLoading: false,
    requestId: null,
    status: null,
    error: null,
    retryAfter: null,
  });

  const submitRequest = useCallback(async (request: FundRequest) => {
    const apiUrl = process.env.NEXT_PUBLIC_API_URL || "";
    setState({
      isLoading: true,
      requestId: null,
      status: null,
      error: null,
      retryAfter: null,
    });

    try {
      const response = await fetch(`${apiUrl}/fund`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(request),
      });

      if (response.status === 429) {
        const errorBody: ErrorResponse = await response.json();
        const retryAfterHeader = response.headers.get("retry-after");
        const retryAfter = retryAfterHeader
          ? parseInt(retryAfterHeader, 10)
          : errorBody.retry_after || null;

        setState({
          isLoading: false,
          requestId: null,
          status: null,
          error: errorBody.error || "Rate limited. Please try again later.",
          retryAfter,
        });
        return;
      }

      if (!response.ok) {
        const errorBody = await response.json().catch(() => null);
        setState({
          isLoading: false,
          requestId: null,
          status: null,
          error: errorBody?.error || `Request failed with status ${response.status}`,
          retryAfter: null,
        });
        return;
      }

      const data: FundResponse = await response.json();
      setState({
        isLoading: false,
        requestId: data.request_id,
        status: data.status,
        error: null,
        retryAfter: null,
      });
    } catch (err) {
      setState({
        isLoading: false,
        requestId: null,
        status: null,
        error: err instanceof Error ? err.message : "Network error. Is the API running?",
        retryAfter: null,
      });
    }
  }, []);

  const pollStatus = useCallback(async (requestId: string): Promise<RequestStatus | null> => {
    const apiUrl = process.env.NEXT_PUBLIC_API_URL || "";
    try {
      const response = await fetch(`${apiUrl}/status/${requestId}`);
      if (!response.ok) return null;
      const data = await response.json();
      return data.status as RequestStatus;
    } catch {
      return null;
    }
  }, []);

  const reset = useCallback(() => {
    setState({
      isLoading: false,
      requestId: null,
      status: null,
      error: null,
      retryAfter: null,
    });
  }, []);

  const updateStatus = useCallback((status: RequestStatus) => {
    setState((prev) => ({ ...prev, status }));
  }, []);

  return { ...state, submitRequest, pollStatus, reset, updateStatus };
}
