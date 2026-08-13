import { describe, it, expect } from "vitest";
import { isValidStellarAddress, isValidContractAddress, shortAddress } from "../lib/stellar";

describe("isValidStellarAddress", () => {
  it("rejects addresses not starting with G", () => {
    expect(isValidStellarAddress("ABC123")).toBe(false);
  });

  it("rejects empty strings", () => {
    expect(isValidStellarAddress("")).toBe(false);
  });

  it("rejects too short addresses", () => {
    expect(isValidStellarAddress("GABC")).toBe(false);
  });

  it("rejects addresses with invalid characters (O, I, l, 0)", () => {
    // These characters are not valid in Stellar strkey encoding
    expect(isValidStellarAddress("G0O0I0L000000000000000000000000000000000000000000000000")).toBe(false);
  });

  it("returns boolean for any input", () => {
    expect(typeof isValidStellarAddress("anything")).toBe("boolean");
    expect(typeof isValidStellarAddress("G" + "A".repeat(55))).toBe("boolean");
  });
});

describe("isValidContractAddress", () => {
  it("rejects addresses not starting with C", () => {
    expect(isValidContractAddress("GABC123")).toBe(false);
  });

  it("rejects empty strings", () => {
    expect(isValidContractAddress("")).toBe(false);
  });

  it("returns boolean for any input", () => {
    expect(typeof isValidContractAddress("anything")).toBe("boolean");
  });
});

describe("shortAddress", () => {
  it("shortens a long address", () => {
    const address = "GBCX6ENSGYFBM3NQY3FHX7GMF4HX7GMF4HX7GMF4HX7GMF4HX7GMF4HX7G";
    const result = shortAddress(address);
    expect(result).toContain("...");
    expect(result.length).toBeLessThan(address.length);
  });

  it("returns short addresses as-is", () => {
    expect(shortAddress("GABC")).toBe("GABC");
  });

  it("returns short addresses as-is", () => {
    // Very short addresses (under 12 chars) should not be shortened
    expect(shortAddress("GABC")).toBe("GABC");
  });
});
