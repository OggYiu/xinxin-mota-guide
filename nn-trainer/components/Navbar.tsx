"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

const NAV_ITEMS = [
  { href: "/", label: "Dashboard", tag: "Overview" },
  { href: "/train", label: "Neural Training Lab", tag: "Step-by-Step" },
  { href: "/tree", label: "57-Floor Tree", tag: "Milestones" },
];

export function Navbar() {
  const pathname = usePathname();

  return (
    <header className="sticky top-0 z-40 border-b border-slate-800/80 bg-[#070b14]/85 backdrop-blur-md">
      <div className="mx-auto flex h-16 max-w-7xl items-center justify-between px-4 sm:px-6 lg:px-8">
        <Link href="/" className="flex items-center gap-3 group">
          <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-emerald-500/40 bg-emerald-500/10 text-emerald-400 font-mono font-bold text-sm shadow-sm shadow-emerald-500/10 group-hover:bg-emerald-500/20 transition-colors">
            NN
          </div>
          <div>
            <div className="text-sm font-semibold tracking-tight text-slate-100">
              新新魔塔 Ver 1.1 · Neural Studio
            </div>
            <div className="text-[11px] text-slate-400">
              Region-Event Graph + OpenAI-ES + Monte Carlo NRPA
            </div>
          </div>
        </Link>

        <nav className="flex items-center gap-1 sm:gap-2">
          {NAV_ITEMS.map((item) => {
            const active =
              item.href === "/"
                ? pathname === "/"
                : pathname.startsWith(item.href);
            return (
              <Link
                key={item.href}
                href={item.href}
                className={`flex items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  active
                    ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                    : "text-slate-300 hover:bg-slate-800/70 hover:text-white border border-transparent"
                }`}
              >
                <span>{item.label}</span>
                <span
                  className={`hidden md:inline-block rounded px-1.5 py-0.5 text-[10px] font-mono ${
                    active
                      ? "bg-emerald-500/20 text-emerald-200"
                      : "bg-slate-800 text-slate-400"
                  }`}
                >
                  {item.tag}
                </span>
              </Link>
            );
          })}
        </nav>
      </div>
    </header>
  );
}
