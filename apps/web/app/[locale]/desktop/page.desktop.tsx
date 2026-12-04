import type { Metadata } from "next";
import { DesktopHomeClient } from "@scoutreporter/ui/desktop/DesktopHomeClient";
import { paramsLocale, type LocaleParams } from "@/lib/site";

/* Desktop app only (built from page.desktop.tsx with SCOUTREPORTER_TARGET=desktop). */
export const metadata: Metadata = { title: { absolute: "Scans | Scout Reporter" }, robots: { index: false } };

export default async function DesktopPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return <DesktopHomeClient />;
}
