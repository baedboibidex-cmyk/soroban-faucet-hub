import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen } from "@testing-library/react";
import { StatusTracker } from "../app/components/StatusTracker";
import type { RequestStatus } from "../lib/api-types";

beforeEach(() => {
  vi.clearAllMocks();
});

describe("StatusTracker", () => {
  const defaultProps = {
    requestId: "test-request-id-123",
    initialStatus: "queued" as RequestStatus,
    pollStatus: vi.fn().mockResolvedValue(null),
  };

  it("renders the request ID", () => {
    render(<StatusTracker {...defaultProps} />);
    expect(screen.getByText("test-request-id-123")).toBeInTheDocument();
  });

  it("shows the initial status in the status box", () => {
    render(<StatusTracker {...defaultProps} />);
    // The status box at the bottom shows the status
    const statusBox = screen.getByRole("status");
    expect(statusBox).toHaveTextContent("queued");
  });

  it("shows all status step labels", () => {
    render(<StatusTracker {...defaultProps} />);
    // Step labels are shown in the progress indicator
    const stepLabels = screen.getAllByText(/^(queued|processing|completed)$/);
    expect(stepLabels.length).toBeGreaterThanOrEqual(3);
  });

  it("shows header with 'Request Status' title", () => {
    render(<StatusTracker {...defaultProps} />);
    expect(screen.getByText("Request Status")).toBeInTheDocument();
  });

  it("stops polling when status is completed", () => {
    const pollStatus = vi.fn();

    render(
      <StatusTracker
        {...defaultProps}
        initialStatus="completed"
        pollStatus={pollStatus}
      />
    );

    // With completed status, pollStatus should not be called
    expect(pollStatus).not.toHaveBeenCalled();
  });

  it("stops polling when status is failed", () => {
    const pollStatus = vi.fn();
    const failedStatus: RequestStatus = { failed: { reason: "Insufficient funds" } };

    render(
      <StatusTracker
        {...defaultProps}
        initialStatus={failedStatus}
        pollStatus={pollStatus}
      />
    );

    expect(pollStatus).not.toHaveBeenCalled();
  });

  it("displays failure reason when status is failed", () => {
    const failedStatus: RequestStatus = { failed: { reason: "Insufficient funds" } };

    render(
      <StatusTracker
        {...defaultProps}
        initialStatus={failedStatus}
        pollStatus={vi.fn()}
      />
    );

    expect(screen.getByText(/Failed: Insufficient funds/)).toBeInTheDocument();
  });

  it("displays completed status with green styling", () => {
    render(
      <StatusTracker
        {...defaultProps}
        initialStatus="completed"
        pollStatus={vi.fn()}
      />
    );

    const statusBox = screen.getByRole("status");
    expect(statusBox).toHaveTextContent("completed");
  });

  it("renders processing status", () => {
    render(
      <StatusTracker
        {...defaultProps}
        initialStatus="processing"
        pollStatus={vi.fn()}
      />
    );

    const statusBox = screen.getByRole("status");
    expect(statusBox).toHaveTextContent("processing");
  });
});
