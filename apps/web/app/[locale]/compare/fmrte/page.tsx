import { CompareVs } from "@/components/CompareVs";
import { pageMetadata, paramsLocale, type LocaleParams } from "@/lib/site";

export const generateMetadata = pageMetadata({
  page: "compareFmrte",
  path: "/compare/fmrte",
});

export default async function FmrteComparePage({ params }: LocaleParams) {
  await paramsLocale(params);
  return (
    <CompareVs
      path="/compare/fmrte"
      page="fmrte"
      rival="fmrte"
      crumb="Scout Reporter vs FMRTE"
      stronger={["edit", "platforms", "stats"]}
      different={["readOnly", "free", "weights", "potential", "team"]}
      faq={["cheat", "price", "mac"]}
    />
  );
}
