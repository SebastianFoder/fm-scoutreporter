"use client";

import { useTranslations } from "next-intl";
import { ImportPanel, STORAGE_FULL_MESSAGE } from "./ImportPanel";
import { usePlayersData } from "./PlayersDataProvider";
import { VIEW_HIDDEN, VIEW_STANDARD } from "@scoutreporter/core/view-files";

/** CSV import + view download, shared by Players and Best XI (both use the same imported data). */
export function CsvImportPanel({
  testFixture = "attribute",
  extraSamples,
  onImported,
}: {
  /** Fixture name served by /api/fixtures/[name]. */
  testFixture?: string;
  extraSamples?: { fixture: string; label: string }[];
  onImported?: () => void;
}) {
  const { state, setCsvText, clear } = usePlayersData();
  const count = state.players.length;
  const t = useTranslations("importer.players");
  const tAttributes = useTranslations("fm.attributes");

  return (
    <ImportPanel
      title={count > 0 ? t("imported", { count }) : t("title")}
      description={t.rich("description", {
        professionalism: tAttributes("professionalism"),
        code: (chunks) => <code>{chunks}</code>,
        standard: (chunks) => (
          <a href={VIEW_STANDARD.href} className="link">
            {chunks}
          </a>
        ),
        hidden: (chunks) => (
          <a href={VIEW_HIDDEN.href} className="link">
            {chunks}
          </a>
        ),
      })}
      testFixture={testFixture}
      extraSamples={extraSamples}
      onLoad={async (text, info) => ((await setCsvText(text, info)) ? null : STORAGE_FULL_MESSAGE)}
      onClear={clear}
      onImported={onImported}
    />
  );
}
