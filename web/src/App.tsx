import { Columns3, Terminal, Unplug } from "lucide-react";

export function App() {
  return (
    <>
      <header className="flex items-center gap-3 border-b border-line bg-surface px-5 py-4">
        <Columns3 aria-hidden size={20} />
        <strong className="text-[15px]">Agent Control Board</strong>
        <span className="ml-auto flex items-center gap-2 text-ink-2">
          <Unplug aria-hidden size={16} /> Disconnected
        </span>
      </header>
      <main className="mx-auto max-w-5xl px-5 py-8">
        <h1 className="text-xl font-semibold">Agents</h1>
        <p className="mt-2 mb-6 text-ink-2">
          This build previews the board. Session monitoring is off.
        </p>
        {["Claude Code", "Codex"].map((name) => (
          <section key={name} className="mb-3 flex flex-wrap items-center gap-3 rounded-lg border border-line bg-surface p-4">
            <Terminal size={16} aria-hidden />
            <h2 className="font-semibold">{name}</h2>
            <span className="ml-auto text-ink-2">Awaiting connection</span>
          </section>
        ))}
      </main>
    </>
  );
}
