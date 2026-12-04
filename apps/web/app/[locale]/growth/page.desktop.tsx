import type { Metadata } from "next";
import { GrowthClient } from "@scoutreporter/ui/desktop/GrowthClient";
import { paramsLocale, type LocaleParams } from "@/lib/site";

/* Desktop app only (built from page.desktop.tsx with SCOUTREPORTER_TARGET=desktop). */
export const metadata: Metadata = { title: { absolute: "Growth | Scout Reporter" }, robots: { index: false } };

export default async function GrowthPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return <GrowthClient />;
}
