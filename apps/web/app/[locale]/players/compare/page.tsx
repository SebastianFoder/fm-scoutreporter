import { Suspense } from "react";
import ComparePageClient from "@scoutreporter/ui/features/attribute/compare/ComparePageClient";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function AttributeComparePage({ params }: LocaleParams) {
  await paramsLocale(params);
  return (
    <Suspense fallback={null}>
      <ComparePageClient />
    </Suspense>
  );
}
