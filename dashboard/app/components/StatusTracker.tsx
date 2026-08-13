"use client";

import { useEffect, useState } from "react";
import type { RequestStatus } from "@/lib/api-types";
import { isFailedStatus, getStatusLabel } from "@/lib/api-types";

interface StatusTrackerProps {
  requestId: string;
  initialStatus: RequestStatus;
  pollStatus: (requestId: string) => Promise<RequestStatus | null>;
}

const STATUS_STEPS = ["queued", "processing", "completed"] as const;

function getStepIndex(status: RequestStatus): number {
  if (isFailedStatus(status)) return -1;
  switch (status) {
    case "queued":
      return 0;
    case "processing":
      return 1;
    case "completed":
      return 2;
    default:
      return -1;
  }
}

export function StatusTracker({
  requestId,
  initialStatus,
  pollStatus,
}: StatusTrackerProps) {
  const [status, setStatus] = useState<RequestStatus>(initialStatus);
  const [attempts, setAttempts] = useState(0);

  useEffect(() => {
    if (isFailedStatus(status) || status === "completed") return;

    const interval = setInterval(async () => {
      const newStatus = await pollStatus(requestId);
      if (newStatus) {
        setStatus(newStatus);
        setAttempts((a) => a + 1);
      }
    }, 2500);

    return () => clearInterval(interval);
  }, [requestId, status, pollStatus]);

  const stepIndex = getStepIndex(status);
  const isFailed = isFailedStatus(status);

  return (
    <div className="rounded-xl border border-gray-200 bg-white p-6 shadow-sm dark:border-gray-800 dark:bg-gray-950">
      <div className="mb-4">
        <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
          Request Status
        </h3>
        <p className="font-mono text-sm text-gray-500">{requestId}</p>
      </div>

      <div className="mb-6">
        <div className="flex items-center justify-between">
          {STATUS_STEPS.map((step, index) => (
            <div key={step} className="flex flex-1 items-center">
              <div className="flex flex-col items-center">
                <div
                  className={`flex h-10 w-10 items-center justify-center rounded-full text-sm font-bold transition-colors ${
                    isFailed && index > stepIndex
                      ? "bg-gray-100 text-gray-400 dark:bg-gray-800"
                      : index <= stepIndex
                        ? "bg-blue-600 text-white"
                        : "bg-gray-100 text-gray-500 dark:bg-gray-800"
                  }`}
                >
                  {isFailed && index === stepIndex + 1 ? "!" : index + 1}
                </div>
                <span className="mt-2 text-xs capitalize text-gray-600 dark:text-gray-400">
                  {step}
                </span>
              </div>
              {index < STATUS_STEPS.length - 1 && (
                <div
                  className={`mx-2 h-0.5 flex-1 transition-colors ${
                    index < stepIndex
                      ? "bg-blue-600"
                      : "bg-gray-200 dark:bg-gray-700"
                  }`}
                />
              )}
            </div>
          ))}
        </div>
      </div>

      <div
        role="status"
        className={`rounded-lg p-4 ${
          isFailed
            ? "bg-red-50 text-red-800 dark:bg-red-950 dark:text-red-300"
            : status === "completed"
              ? "bg-green-50 text-green-800 dark:bg-green-950 dark:text-green-300"
              : "bg-blue-50 text-blue-800 dark:bg-blue-950 dark:text-blue-300"
        }`}
      >
        <p className="font-medium">{getStatusLabel(status)}</p>
        {attempts > 0 && !isFailed && status !== "completed" && (
          <p className="mt-1 text-xs opacity-70">
            Polling... (attempt {attempts})
          </p>
        )}
      </div>
    </div>
  );
}
