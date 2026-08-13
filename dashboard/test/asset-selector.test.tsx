import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { AssetSelector } from "../app/components/AssetSelector";

describe("AssetSelector", () => {
  const defaultProps = {
    assetType: "xlm" as const,
    onAssetTypeChange: vi.fn(),
    contractId: "",
    onContractIdChange: vi.fn(),
  };

  it("renders both asset type buttons", () => {
    render(<AssetSelector {...defaultProps} />);
    expect(screen.getByText("XLM (Native)")).toBeInTheDocument();
    expect(screen.getByText("SEP-41 Token")).toBeInTheDocument();
  });

  it("calls onAssetTypeChange when XLM is clicked", () => {
    render(<AssetSelector {...defaultProps} />);
    fireEvent.click(screen.getByText("XLM (Native)"));
    expect(defaultProps.onAssetTypeChange).toHaveBeenCalledWith("xlm");
  });

  it("calls onAssetTypeChange when SEP-41 is clicked", () => {
    render(<AssetSelector {...defaultProps} />);
    fireEvent.click(screen.getByText("SEP-41 Token"));
    expect(defaultProps.onAssetTypeChange).toHaveBeenCalledWith("sep41");
  });

  it("shows contract ID input when SEP-41 is selected", () => {
    render(<AssetSelector {...defaultProps} assetType="sep41" />);
    expect(screen.getByPlaceholderText("C...")).toBeInTheDocument();
  });

  it("does not show contract ID input when XLM is selected", () => {
    render(<AssetSelector {...defaultProps} assetType="xlm" />);
    expect(screen.queryByPlaceholderText("C...")).not.toBeInTheDocument();
  });

  it("calls onContractIdChange when contract ID is entered", () => {
    render(<AssetSelector {...defaultProps} assetType="sep41" />);
    const input = screen.getByPlaceholderText("C...");
    fireEvent.change(input, { target: { value: "CABC123" } });
    expect(defaultProps.onContractIdChange).toHaveBeenCalledWith("CABC123");
  });

  it("highlights active asset type button", () => {
    render(<AssetSelector {...defaultProps} assetType="xlm" />);
    const xlmButton = screen.getByText("XLM (Native)");
    expect(xlmButton.className).toContain("bg-blue-600");
  });
});
