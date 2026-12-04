import { getRequestConfig } from "next-intl/server";
import { DEFAULT_LOCALE, isLocale } from "@scoutreporter/ui/i18n/locales";
import { loadMessages } from "@scoutreporter/ui/i18n/messages";

/**
 * The language for this request: the app/[locale] segment, which the pages pass to next-intl
 * (setRequestLocale, see paramsLocale in lib/site.ts). proxy.ts puts it there: on the website from
 * the URL (/da/players is Danish, /players English); in the desktop app, whose URLs carry no
 * language, from the NEXT_LOCALE cookie the app sends (the language picker's choice), else
 * Windows' languages (Accept-Language), else English. Reading no headers or cookies here is what
 * lets the pages be built ahead of time.
 */
export default getRequestConfig(async ({ requestLocale }) => {
  const requested = await requestLocale;
  const locale = isLocale(requested) ? requested : DEFAULT_LOCALE;
  return { locale, messages: await loadMessages(locale) };
});
