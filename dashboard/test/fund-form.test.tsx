import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { FundForm } from "../app/components/FundForm";

// Mock fetch globally
const mockFetch = vi.fn();
vi.stubGlobal("fetch", mockFetch);

beforeEach(() => {
  vi.clearAllMocks();
  process.env.NEXT_PUBLIC_API_URL = "http://localhost:3000";
});

describe("FundForm", () => {
  it("renders the form elements", () => {
    render(<FundForm />);
    expect(screen.getByText("Destination Address")).toBeInTheDocument();
    expect(screen.getByText("Asset Type")).toBeInTheDocument();
    expect(screen.getByText("Request Funds")).toBeInTheDocument();
  });

  it("has Connect Wallet and Manual Entry buttons", () => {
    render(<FundForm />);
    expect(screen.getByText("Connect Wallet")).toBeInTheDocument();
    expect(screen.getByText("Manual Entry")).toBeInTheDocument();
  });

  it("has XLM and SEP-41 asset buttons", () => {
    render(<FundForm />);
    expect(screen.getByText("XLM (Native)")).toBeInTheDocument();
    expect(screen.getByText("SEP-41 Token")).toBeInTheDocument();
  });

  it("disables submit button when address is empty", () => {
    render(<FundForm />);
    const submitButton = screen.getByText("Request Funds");
    expect(submitButton).toBeDisabled();
  });

  it("shows validation error for invalid address", async () => {
    render(<FundForm />);
    const input = screen.getByPlaceholderText("G...");
    fireEvent.change(input, { target: { value: "invalid" } });

    await waitFor(() => {
      expect(screen.getByText(/Invalid Stellar address/)).toBeInTheDocument();
    });
  });

  it("shows SEP-41 contract input when SEP-41 is selected", () => {
    render(<FundForm />);
    fireEvent.click(screen.getByText("SEP-41 Token"));
    expect(screen.getByPlaceholderText("C...")).toBeInTheDocument();
  });

  it("hides contract input when XLM is selected", () => {
    render(<FundForm />);
    fireEvent.click(screen.getByText("SEP-41 Token"));
    expect(screen.getByPlaceholderText("C...")).toBeInTheDocument();
    fireEvent.click(screen.getByText("XLM (Native)"));
    expect(screen.queryByPlaceholderText("C...")).not.toBeInTheDocument();
  });
});
