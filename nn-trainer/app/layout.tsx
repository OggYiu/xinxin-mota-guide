import type { Metadata } from "next";
import { Geist, Geist_Mono } from "next/font/google";
import { Navbar } from "@/components/Navbar";
import "./globals.css";

const geistSans = Geist({
  variable: "--font-geist-sans",
  subsets: ["latin"],
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "新新魔塔 Ver 1.1 · Neural Network Training Studio",
  description:
    "Step-by-step Neural Policy (OpenAI-ES) & Monte Carlo NRPA training studio on the 57-floor Magic Tower Region-Event Graph.",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="en"
      className={`${geistSans.variable} ${geistMono.variable} h-full antialiased dark`}
    >
      <body className="min-h-full flex flex-col bg-[#070b14] text-slate-100 selection:bg-emerald-500/30">
        <Navbar />
        <main className="flex-1 mx-auto w-full max-w-7xl px-4 py-8 sm:px-6 lg:px-8">
          {children}
        </main>
        <footer className="border-t border-slate-800/70 py-5 text-center text-xs text-slate-500">
          新新魔塔 Ver 1.1 · Rust 57-Floor Region-Event Graph + Pure-Rust Neural Policy (677 weights) + Monte Carlo NRPA · Next.js 16
        </footer>
      </body>
    </html>
  );
}
