import { FundForm } from "./components/FundForm";

export default function Home() {
  return (
    <div className="flex min-h-screen flex-col items-center bg-gray-50 dark:bg-gray-950">
      <header className="w-full border-b border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-950">
        <div className="mx-auto flex max-w-2xl items-center justify-between px-6 py-4">
          <h1 className="text-xl font-bold text-gray-900 dark:text-gray-100">
            Soroban Faucet Hub
          </h1>
          <span className="rounded-full bg-blue-100 px-3 py-1 text-xs font-medium text-blue-800 dark:bg-blue-900 dark:text-blue-300">
            Testnet
          </span>
        </div>
      </header>

      <main className="w-full max-w-2xl flex-1 px-6 py-10">
        <div className="mb-8">
          <h2 className="text-2xl font-bold text-gray-900 dark:text-gray-100">
            Request Testnet Funds
          </h2>
          <p className="mt-2 text-gray-600 dark:text-gray-400">
            Get XLM or SEP-41 tokens for testing on the Soroban testnet.
            Connect your Freighter wallet or paste a Stellar address.
          </p>
        </div>

        <div className="rounded-2xl border border-gray-200 bg-white p-6 shadow-sm dark:border-gray-800 dark:bg-gray-950">
          <FundForm />
        </div>

        <footer className="mt-10 text-center text-sm text-gray-500 dark:text-gray-500">
          <p>
            Soroban Faucet Hub &mdash; Testnet token distribution for Soroban dApp developers.
          </p>
        </footer>
      </main>
    </div>
  );
}
