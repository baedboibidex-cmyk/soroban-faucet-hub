"use client";

import { useState } from "react";
import { useFreighter } from "@/lib/use-freighter";
import { isValidStellarAddress } from "@/lib/stellar";
import type { FundMode } from "@/lib/api-types";

interface AddressInputProps {
  value: string;
  onChange: (address: string) => void;
}

export function AddressInput({ value, onChange }: AddressInputProps) {
  const [mode, setMode] = useState<FundMode>("manual");
  const [manualInput, setManualInput] = useState("");
  const [manualError, setManualError] = useState<string | null>(null);

  const { isConnected, address: walletAddress, isLoading, error: walletError, connect, disconnect } = useFreighter();

  const handleModeChange = (newMode: FundMode) => {
    setMode(newMode);
    if (newMode === "wallet" && walletAddress) {
      onChange(walletAddress);
    } else if (newMode === "manual") {
      setManualInput(value);
    }
  };

  const handleWalletConnect = async () => {
    await connect();
  };

  const handleManualChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const input = e.target.value.trim();
    setManualInput(input);
    if (input && !isValidStellarAddress(input)) {
      setManualError("Invalid Stellar address. Must start with G and be 56 characters.");
    } else {
      setManualError(null);
      if (input) onChange(input);
    }
  };

  const displayAddress = mode === "wallet" ? walletAddress : manualInput;

  return (
    <div className="space-y-3">
      <label className="block text-sm font-medium text-gray-700 dark:text-gray-300">
        Destination Address
      </label>

      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => handleModeChange("wallet")}
          className={`flex-1 rounded-lg px-4 py-2 text-sm font-medium transition-colors ${
            mode === "wallet"
              ? "bg-blue-600 text-white"
              : "bg-gray-100 text-gray-700 hover:bg-gray-200 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700"
          }`}
        >
          Connect Wallet
        </button>
        <button
          type="button"
          onClick={() => handleModeChange("manual")}
          className={`flex-1 rounded-lg px-4 py-2 text-sm font-medium transition-colors ${
            mode === "manual"
              ? "bg-blue-600 text-white"
              : "bg-gray-100 text-gray-700 hover:bg-gray-200 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700"
          }`}
        >
          Manual Entry
        </button>
      </div>

      {mode === "wallet" ? (
        <div className="space-y-2">
          {!isConnected ? (
            <button
              type="button"
              onClick={handleWalletConnect}
              disabled={isLoading}
              className="w-full rounded-lg border border-blue-600 bg-white px-4 py-3 text-blue-600 transition-colors hover:bg-blue-50 disabled:opacity-50 dark:bg-gray-900 dark:text-blue-400 dark:hover:bg-gray-800"
            >
              {isLoading ? "Connecting..." : "Connect Freighter Wallet"}
            </button>
          ) : (
            <div className="rounded-lg border border-green-200 bg-green-50 p-3 dark:border-green-800 dark:bg-green-950">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-xs text-green-600 dark:text-green-400">Connected</span>
                  <p className="font-mono text-sm text-green-800 dark:text-green-300">
                    {walletAddress}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={disconnect}
                  className="text-xs text-red-600 hover:text-red-800 dark:text-red-400"
                >
                  Disconnect
                </button>
              </div>
            </div>
          )}
          {walletError && (
            <p className="text-sm text-red-600 dark:text-red-400">{walletError}</p>
          )}
        </div>
      ) : (
        <div>
          <input
            type="text"
            value={manualInput}
            onChange={handleManualChange}
            placeholder="G..."
            className={`w-full rounded-lg border bg-white px-4 py-3 font-mono text-sm text-gray-900 placeholder-gray-400 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-100 dark:placeholder-gray-500 ${
              manualError ? "border-red-500" : "border-gray-300 dark:border-gray-700"
            }`}
          />
          {manualError && (
            <p className="mt-1 text-sm text-red-600 dark:text-red-400">{manualError}</p>
          )}
        </div>
      )}

      {displayAddress && (
        <input type="hidden" name="address" value={displayAddress} />
      )}
    </div>
  );
}
