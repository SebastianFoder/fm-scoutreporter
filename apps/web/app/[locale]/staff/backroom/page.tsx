import BackroomClient from "@scoutreporter/ui/features/staff/BackroomClient";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function BackroomPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return <BackroomClient />;
}
