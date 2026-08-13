"use client";

import { useState } from "react";
import { AddressInput } from "./AddressInput";
import { AssetSelector } from "./AssetSelector";
import { StatusTracker } from "./StatusTracker";
import { useFund } from "@/lib/use-fund";
import { makeAsset } from "@/lib/api-types";
import { isValidStellarAddress } from "@/lib/stellar";
import type { AssetType } from "@/lib/api-types";

export function FundForm() {
  const [address, setAddress] = useState("");
  const [assetType, setAssetType] = useState<AssetType>("xlm");
  const [contractId, setContractId] = useState("");

  const {
    isLoading,
    requestId,
    status,
    error,
    retryAfter,
    submitRequest,
    pollStatus,
    reset,
  } = useFund();

  const canSubmit =
    address &&
    isValidStellarAddress(address) &&
    (assetType === "xlm" || (assetType === "sep41" && contractId));

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSubmit) return;

    const asset = makeAsset(assetType, contractId);
    await submitRequest({ address, asset });
  };

  if (requestId && status) {
    return (
      <div className="space-y-4">
        <StatusTracker
          requestId={requestId}
          initialStatus={status}
          pollStatus={pollStatus}
        />
        <button
          type="button"
          onClick={reset}
          className="w-full rounded-lg border border-gray-300 bg-white px-4 py-3 text-sm font-medium text-gray-700 transition-colors hover:bg-gray-50 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-300 dark:hover:bg-gray-800"
        >
          New Request
        </button>
      </div>
    );
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-6">
      <AddressInput value={address} onChange={setAddress} />

      <AssetSelector
        assetType={assetType}
        onAssetTypeChange={setAssetType}
        contractId={contractId}
        onContractIdChange={setContractId}
      />

      {error && (
        <div className="rounded-lg bg-red-50 p-4 text-red-800 dark:bg-red-950 dark:text-red-300">
          <p className="font-medium">{error}</p>
          {retryAfter && (
            <p className="mt-1 text-sm">
              Retry after {retryAfter} seconds.
            </p>
          )}
        </div>
      )}

      <button
        type="submit"
        disabled={!canSubmit || isLoading}
        className="w-full rounded-lg bg-blue-600 px-4 py-3 text-sm font-semibold text-white transition-colors hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-50"
      >
        {isLoading ? "Submitting..." : "Request Funds"}
      </button>
    </form>
  );
}
