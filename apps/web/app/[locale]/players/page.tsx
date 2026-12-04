import AttributeModeHome from "@scoutreporter/ui/components/AttributeModeHome";
import { WorkedScoutingExample } from "@/components/WorkedScoutingExample";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function PlayersPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return (
    <>
      <AttributeModeHome />
      <WorkedScoutingExample page="players" />
    </>
  );
}
