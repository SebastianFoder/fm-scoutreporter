/**
 * The languages the site and the desktop app are translated into. On the website the language is in
 * the URL (/da/players, see paths.ts and apps/web/proxy.ts); the LOCALE_COOKIE and Accept-Language
 * pick which URL an unprefixed visit is sent to. In the desktop app it is the cookie the app sends,
 * else the OS language, else English.
 */
export const LOCALES = [
  "en", "fr", "de", "es", "es-419", "pt", "it", "nl", "da", "sv", "nb", "pl", "tr", "el", "ru", "ar", "id", "ja", "ko", "zh",
] as const;
export type Locale = (typeof LOCALES)[number];

export const DEFAULT_LOCALE: Locale = "en";

/** next-intl's default cookie name. Holds a Locale. */
export const LOCALE_COOKIE = "NEXT_LOCALE";

/** Flags drawn by components/Flag.tsx. A language is not a country: these are the usual picks. */
export type FlagCode =
  | "gb" | "fr" | "de" | "es" | "mx" | "pt" | "it" | "nl" | "dk" | "se" | "no" | "pl" | "tr" | "gr" | "ru" | "sa" | "id" | "jp" | "kr" | "cn";

/**
 * Each language's name in itself, flag and Intl tag. `short` is the name in the language picker's
 * grid, where the full one doesn't fit. `dir` is the text direction: Arabic reads right to left.
 * Arabic numbers stay Western ("nu-latn"), as FM and its exports write them.
 */
export const LOCALE_INFO: Record<Locale, { name: string; short?: string; flag: FlagCode; intl: string; dir?: "rtl" }> = {
  en: { name: "English", flag: "gb", intl: "en-GB" },
  fr: { name: "Français", flag: "fr", intl: "fr-FR" },
  de: { name: "Deutsch", flag: "de", intl: "de-DE" },
  es: { name: "Español", flag: "es", intl: "es-ES" },
  "es-419": { name: "Español (Latinoamérica)", short: "Español (LatAm)", flag: "mx", intl: "es-419" },
  pt: { name: "Português", flag: "pt", intl: "pt-PT" },
  it: { name: "Italiano", flag: "it", intl: "it-IT" },
  nl: { name: "Nederlands", flag: "nl", intl: "nl-NL" },
  da: { name: "Dansk", flag: "dk", intl: "da-DK" },
  sv: { name: "Svenska", flag: "se", intl: "sv-SE" },
  nb: { name: "Norsk", flag: "no", intl: "nb-NO" },
  pl: { name: "Polski", flag: "pl", intl: "pl-PL" },
  tr: { name: "Türkçe", flag: "tr", intl: "tr-TR" },
  el: { name: "Ελληνικά", flag: "gr", intl: "el-GR" },
  ru: { name: "Русский", flag: "ru", intl: "ru-RU" },
  ar: { name: "العربية", flag: "sa", intl: "ar-u-nu-latn", dir: "rtl" },
  id: { name: "Bahasa Indonesia", flag: "id", intl: "id-ID" },
  ja: { name: "日本語", flag: "jp", intl: "ja-JP" },
  ko: { name: "한국어", flag: "kr", intl: "ko-KR" },
  zh: { name: "简体中文", flag: "cn", intl: "zh-CN" },
};

export function isLocale(value: unknown): value is Locale {
  return typeof value === "string" && (LOCALES as readonly string[]).includes(value);
}

/** BCP 47 tag for Intl / toLocaleString, e.g. "en" → "en-GB" (dates and numbers as before). */
export function intlTag(locale: string): string {
  return isLocale(locale) ? LOCALE_INFO[locale].intl : LOCALE_INFO[DEFAULT_LOCALE].intl;
}

/** Language subtags that mean one of our locales. Norwegian: "no" and Nynorsk read Bokmål fine. */
const ALIASES: Record<string, Locale> = { no: "nb", nn: "nb", in: "id" };

/** The text direction of `locale`'s pages. */
export function localeDir(locale: string): "ltr" | "rtl" {
  return isLocale(locale) && LOCALE_INFO[locale].dir === "rtl" ? "rtl" : "ltr";
}

/**
 * The locale for one Accept-Language tag: "es-MX" is Latin American Spanish (FM's "Español
 * latinoamericano"), "es-ES" and plain "es" Spain's. Other regions don't change the language.
 */
function localeForTag(tag: string): Locale | null {
  const [language, region] = tag.split("-");
  if (language === "es" && region && (region === "419" || /^[a-z]{2}$/.test(region)) && region !== "es") return "es-419";
  const locale = ALIASES[language] ?? language;
  return isLocale(locale) ? locale : null;
}

/** The best of our locales for an Accept-Language header, else English. */
export function negotiateLocale(acceptLanguage: string | null | undefined): Locale {
  if (!acceptLanguage) return DEFAULT_LOCALE;
  const ranked = acceptLanguage
    .split(",")
    .map((part, i) => {
      const [tag, ...params] = part.trim().split(";");
      const q = params.map((p) => p.trim()).find((p) => p.startsWith("q="));
      return { tag: tag.trim().toLowerCase(), q: q ? Number(q.slice(2)) || 0 : 1, i };
    })
    .filter((r) => r.tag && r.q > 0)
    .sort((a, b) => b.q - a.q || a.i - b.i);
  for (const { tag } of ranked) {
    const locale = localeForTag(tag);
    if (locale) return locale;
  }
  return DEFAULT_LOCALE;
}

/** The cookie wins; a missing or unknown value falls back to the browser's languages. */
export function resolveLocale(cookie: string | null | undefined, acceptLanguage: string | null | undefined): Locale {
  return isLocale(cookie) ? cookie : negotiateLocale(acceptLanguage);
}
