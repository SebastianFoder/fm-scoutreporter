"use client";

import { useTranslations } from "next-intl";
import type { FeeStatus } from "@scoutreporter/core/scouting/fee";

/**
 * A fee as the source gives it, with distinct states for a confirmed free agent, a fee the source
 * does not give ("Unknown", never shown as 0) and "Not for Sale".
 */
export function FeeText({ fee, text }: { fee: FeeStatus; text: string | null }) {
  const t = useTranslations("scouting.fee");
  if (fee.kind === "free") {
    return (
      <span className="font-semibold text-positive" title={t("freeTitle")}>
        {t("free")}
      </span>
    );
  }
  if (fee.kind === "unknown") {
    return (
      <span className="italic text-muted" title={t("unknownTitle")}>
        {t("unknown")}
      </span>
    );
  }
  // FM writes ranges ("€1.2M - €2M"): isolated, so right-to-left pages keep their ends in order.
  return (
    <span className="text-muted">
      <bdi>{text}</bdi>
    </span>
  );
}
