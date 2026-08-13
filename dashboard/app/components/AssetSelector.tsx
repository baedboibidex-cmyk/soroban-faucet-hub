"use client";

import { useState } from "react";
import { isValidContractAddress } from "@/lib/stellar";
import type { AssetType } from "@/lib/api-types";

interface AssetSelectorProps {
  assetType: AssetType;
  onAssetTypeChange: (type: AssetType) => void;
  contractId: string;
  onContractIdChange: (id: string) => void;
}

export function AssetSelector({
  assetType,
  onAssetTypeChange,
  contractId,
  onContractIdChange,
}: AssetSelectorProps) {
  const [contractError, setContractError] = useState<string | null>(null);

  const handleContractIdChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value.trim();
    onContractIdChange(value);
    if (value && !isValidContractAddress(value)) {
      setContractError("Invalid contract address. Must start with C and be 56 characters.");
    } else {
      setContractError(null);
    }
  };

  return (
    <div className="space-y-3">
      <label className="block text-sm font-medium text-gray-700 dark:text-gray-300">
        Asset Type
      </label>

      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => onAssetTypeChange("xlm")}
          className={`flex-1 rounded-lg px-4 py-2 text-sm font-medium transition-colors ${
            assetType === "xlm"
              ? "bg-blue-600 text-white"
              : "bg-gray-100 text-gray-700 hover:bg-gray-200 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700"
          }`}
        >
          XLM (Native)
        </button>
        <button
          type="button"
          onClick={() => onAssetTypeChange("sep41")}
          className={`flex-1 rounded-lg px-4 py-2 text-sm font-medium transition-colors ${
            assetType === "sep41"
              ? "bg-blue-600 text-white"
              : "bg-gray-100 text-gray-700 hover:bg-gray-200 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700"
          }`}
        >
          SEP-41 Token
        </button>
      </div>

      {assetType === "sep41" && (
        <div>
          <input
            type="text"
            value={contractId}
            onChange={handleContractIdChange}
            placeholder="C..."
            className={`w-full rounded-lg border bg-white px-4 py-3 font-mono text-sm text-gray-900 placeholder-gray-400 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-100 dark:placeholder-gray-500 ${
              contractError ? "border-red-500" : "border-gray-300 dark:border-gray-700"
            }`}
          />
          {contractError && (
            <p className="mt-1 text-sm text-red-600 dark:text-red-400">{contractError}</p>
          )}
        </div>
      )}
    </div>
  );
}
