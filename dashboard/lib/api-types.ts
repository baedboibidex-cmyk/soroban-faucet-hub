// API request/response types matching crates/api/src/lib.rs

export interface FundRequest {
  address: string;
  asset: Asset;
  amount?: number;
}

export type Asset =
  | { xlm: null }
  | { sep41: { contract_id: string } };

export type RequestStatus =
  | "queued"
  | "processing"
  | "completed"
  | { failed: { reason: string } };

export interface FundResponse {
  request_id: string;
  status: RequestStatus;
}

export interface ErrorResponse {
  error: string;
  retry_after?: number;
}

export interface StatusResponse {
  request_id: string;
  status: RequestStatus;
  message?: string;
}

export type FundMode = "wallet" | "manual";
export type AssetType = "xlm" | "sep41";

export function makeAsset(type: AssetType, contractId?: string): Asset {
  if (type === "xlm") {
    return { xlm: null };
  }
  if (!contractId) {
    throw new Error("Contract ID is required for SEP-41 tokens");
  }
  return { sep41: { contract_id: contractId } };
}

export function isFailedStatus(status: RequestStatus): status is { failed: { reason: string } } {
  return typeof status === "object" && status !== null && "failed" in status;
}

export function getStatusLabel(status: RequestStatus): string {
  if (isFailedStatus(status)) {
    return `Failed: ${status.failed.reason}`;
  }
  return status;
}
