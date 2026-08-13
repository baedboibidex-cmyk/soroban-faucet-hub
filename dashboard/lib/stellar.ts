import { StrKey } from "@stellar/stellar-sdk";

/**
 * Validate a Stellar public key address.
 * Returns true if the address is a valid G... public key.
 */
export function isValidStellarAddress(address: string): boolean {
  try {
    StrKey.decodeEd25519PublicKey(address);
    return true;
  } catch {
    return false;
  }
}

/**
 * Validate a Stellar contract address.
 * Returns true if the address is a valid C... contract address.
 */
export function isValidContractAddress(address: string): boolean {
  try {
    StrKey.decodeContract(address);
    return true;
  } catch {
    return false;
  }
}

/**
 * Get a short display version of a Stellar address.
 * e.g. "GABC...XYZ"
 */
export function shortAddress(address: string): string {
  if (address.length <= 12) return address;
  return `${address.slice(0, 6)}...${address.slice(-4)}`;
}
