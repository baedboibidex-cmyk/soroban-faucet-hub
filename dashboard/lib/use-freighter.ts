"use client";

import { useState, useCallback, useEffect } from "react";
import * as Freighter from "@stellar/freighter-api";

interface FreighterState {
  isConnected: boolean;
  address: string | null;
  isLoading: boolean;
  error: string | null;
}

export function useFreighter() {
  const [state, setState] = useState<FreighterState>({
    isConnected: false,
    address: null,
    isLoading: false,
    error: null,
  });

  const connect = useCallback(async () => {
    setState((prev) => ({ ...prev, isLoading: true, error: null }));
    try {
      const access = await Freighter.requestAccess();
      if (access.error) {
        setState((prev) => ({
          ...prev,
          isLoading: false,
          error: access.error,
        }));
        return;
      }
      setState({
        isConnected: true,
        address: access.address,
        isLoading: false,
        error: null,
      });
    } catch (err) {
      setState((prev) => ({
        ...prev,
        isLoading: false,
        error: err instanceof Error ? err.message : "Failed to connect wallet",
      }));
    }
  }, []);

  const disconnect = useCallback(() => {
    setState({
      isConnected: false,
      address: null,
      isLoading: false,
      error: null,
    });
  }, []);

  // Check if Freighter is already connected on mount
  useEffect(() => {
    async function checkConnection() {
      try {
        const connected = await Freighter.isConnected();
        if (connected) {
          const address = await Freighter.getAddress();
          setState({
            isConnected: true,
            address: address.address,
            isLoading: false,
            error: null,
          });
        }
      } catch {
        // Freighter not available or not connected
      }
    }
    checkConnection();
  }, []);

  return { ...state, connect, disconnect };
}
