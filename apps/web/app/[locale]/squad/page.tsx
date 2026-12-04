import SquadClient from "@scoutreporter/ui/features/squad/SquadClient";
import { WorkedScoutingExample } from "@/components/WorkedScoutingExample";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function SquadPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return (
    <>
      <SquadClient />
      <WorkedScoutingExample page="squad" />
    </>
  );
}
