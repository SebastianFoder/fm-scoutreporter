import BestXiClient from "@scoutreporter/ui/features/best-xi/BestXiClient";
import { WorkedScoutingExample } from "@/components/WorkedScoutingExample";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function BestXiPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return (
    <>
      <BestXiClient />
      <WorkedScoutingExample page="bestXi" />
    </>
  );
}
