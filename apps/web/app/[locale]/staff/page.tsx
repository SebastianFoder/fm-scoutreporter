import StaffClient from "@scoutreporter/ui/features/staff/StaffClient";
import { paramsLocale, type LocaleParams } from "@/lib/site";

export default async function StaffPage({ params }: LocaleParams) {
  await paramsLocale(params);
  return <StaffClient />;
}
