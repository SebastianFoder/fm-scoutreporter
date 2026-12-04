# Translations

The website and the desktop app are translated into English (the source) and every other language FM
ships: French, German, Spanish, Latin American Spanish, Portuguese, Italian, Dutch, Danish, Swedish,
Norwegian (Bokmål), Polish, Turkish, Greek, Russian, Arabic, Indonesian, Japanese, Korean and
Simplified Chinese, with [next-intl](https://next-intl.dev).

On the website the language is in the URL: English has no prefix (`/players`), every other language
does (`/da/players`, `/ko/faq`). The pages live under `apps/web/app/[locale]` and are built ahead
of time in every language, so the CDN serves them without rendering per request. `apps/web/proxy.ts`
serves a prefixed URL as it is and rewrites an unprefixed one to `/en/...` (the visitor still sees
`/players`); `/en/...` itself redirects to the unprefixed URL. Every page and layout that uses
next-intl on the server takes the language from its params (`paramsLocale` in `apps/web/lib/site.ts`):
reading headers or cookies there would make every page render per request again. On an unprefixed URL, a visitor who chose another language (the `NEXT_LOCALE` cookie) or whose
browser asks for one (`Accept-Language`, when there is no cookie) is redirected to that language's
URL; crawlers send neither, so they get English. Every page lists its other languages as hreflang
alternates, and the sitemap lists every language.

The desktop app's URLs carry no language: `proxy.ts` rewrites them to the language of the
`NEXT_LOCALE` cookie the app sends (the language picker's choice), else Windows' languages, else
English.

- Links between pages: `Link`, `usePathname` and `useRouter` from `i18n/navigation.tsx`, not from
  `next/link` / `next/navigation`. Write hrefs without the language (`/players`); the current one
  is added (and left off in the desktop app). `usePathname()` returns the path without it.
- Analytics: Umami counts `/da/players` as `/players` (the prefix is dropped before sending, in
  `packages/core/analytics/umami.ts`); the language is the session's `locale` property, and
  switching language sends a `language` event (`components/LocaleAnalytics.tsx`).

## Files

- `locales.ts`: the languages, their flags and Intl tags, and how a visitor's language is negotiated.
- `paths.ts`: the language in URLs (`/da/players`). `navigation.tsx`: language-aware `Link` and hooks.
- `namespaces.ts`: the message namespaces. Client namespaces are sent to the browser; server ones
  (page copy) are only rendered on the server.
- `messages/<locale>/<namespace>.json`: the messages. `en` is the source; every other locale has
  exactly the same keys (`messages.test.ts` checks keys, ICU syntax and that placeholders match).
  A key missing from a translation falls back to English at runtime.
- `hooks.ts`: `useFormatNumber()`, `useIntlLocale()` and `useAttributeLabel()`.

## Writing a component

```tsx
import { useTranslations } from "next-intl";

const t = useTranslations("players");
t("list.title");                                      // "Players"
t("list.count", { count: n });                        // "{count, plural, one {# player} other {# players}}"
t.rich("list.hint", { b: (c) => <b>{c}</b> });        // "Press <b>Import</b> to start"
```

- Client components and plain (non-async) server components: `useTranslations`. Async server
  components: `const t = await getTranslations("home")` from `next-intl/server`.
- Write whole sentences with placeholders, never sentences glued together from pieces: word order
  differs between languages. Use ICU `plural` for anything counted and `select` for variants.
- Keys are camelCase, grouped by screen or component: `players.list.empty.title`.
- Numbers: `useFormatNumber()` (or `useIntlLocale()` for `toLocaleString`), never a hard-coded
  `"en-GB"`. Grouping and decimal separators differ by language.
- Chinese (`zh`) is Simplified Chinese, as FM ships it (简体中文): FM has no Traditional Chinese.
  Chinese browsers (`zh-CN`, `zh-Hans`, `zh-TW`...) all get it.
- Latin American Spanish is `es-419` (FM's "Español (Latinoamérica)"): `es-MX`, `es-AR` and every
  Spanish outside Spain get it; `es` and `es-ES` get Spain's. Portuguese is FM's (European) one,
  which Brazilian browsers get too.
- Arabic (`ar`) is right to left: `localeDir()` sets `dir="rtl"` on the page. Use logical classes
  (`ms-`, `pe-`, `start-`, `text-start`, `border-s`) rather than left/right ones, mirror icons
  that point back or forward (`rtl:-scale-x-100`), and keep the pitch, position maps and charts
  over time left to right (`dir="ltr"`): a left-back plays on the left in every language. Numbers
  stay Western digits (`ar-u-nu-latn`), as in FM.
- Keep the copy's tone. No em dashes anywhere (the lint bans them): use a comma, colon or new sentence.

## Football Manager terms

Players know FM's own wording, so game terms use FM's official translations, read from the FM
install by `scripts/fm-terms`. They live in the `fm` namespace: attributes (`useAttributeLabel()`),
attribute groups, staff attributes and their abbreviations, staff roles, FM27 roles, training
schedules, coaching groups and common terms (`fm.terms.wage`, `fm.terms.bestXi`, ...).

- To add a term: add the English to `messages/en/fm.json`, run
  `node scripts/fm-terms/build-fm-messages.mjs`, and translate by hand only what it reports missing
  (list those keys under the locale in `scripts/fm-terms/manual.json` so a re-run keeps them).
- To check FM's wording for anything else: `node scripts/fm-terms/lookup.mjs "Squad Status"`.

## Not translated

- The product name (Scout Reporter), FM version names (FM26, FM27).
- FM view and file names the user imports into FM (`SCOUT REPORTER Standard`), position codes
  (GK, DC, AMR, ST), grades (S++ to F): they match what FM and the files show.
- Names the user typed (their own weight profiles, saved formations). Built-in names are translated.
- Structured data (JSON-LD) and `llms.txt`: English in every language. Page titles and descriptions
  are translated (`meta` namespace, read by `pageMetadata` in apps/web/lib/site.ts), and canonical
  URLs, hreflang and `og:locale` follow the page's language.
- Data in `packages/core`: it stays English; components translate at display time, by ID.
- Analytics event names, storage keys, console messages.

## Exports from FM in other languages

Separate from the site's own language: FM writes CSV exports in the game's language (German
headers like "Abschluss", positions like "OM (LZ)", money like "€1.4Mio.", staff ratings like
"Kompetent"). `packages/core/parser/export-locale.ts` detects the export's language from its
headers and turns it into the English export the parsers read, for all of FM's languages.

- The words are in `packages/core/parser/export-terms.json`, made by
  `node scripts/fm-terms/build-export-terms.mjs` from FM's language files. FM has many strings with
  the same English text, so the right ones are pinned by real exports: English, German, French, Spanish, Italian, Danish, Swedish, Norwegian, Korean,
  Chinese, Japanese, Arabic, Russian, Greek, Turkish, Portuguese, Polish, Dutch, Latin American Spanish and Indonesian exports of the same view (`packages/core/fixtures/`, `fixtures/de/`, `/fr/`, `/it/`, `/da/`, `/sv/`, `/nb/`, `/ko/`, `/es/`,
  `/zh/`, `/ja/`, `/ar/`, `/ru/`, `/el/`, `/tr/`, `/pt/`, `/pl/`, `/nl/`, `/es-419/`, `/id/`) have the same columns in order: every language FM ships. The Chinese, Japanese,
  Arabic, Russian and Greek ones are of another save, so they are checked against each other (Turkish,
  Portuguese, Polish, Dutch, Latin American Spanish and Indonesian: their Squad exports; their player and staff exports are of other people, checked against
  each other). Another language's exports in `fixtures/<code>/` (listed in the script's
  `LOCAL_FIXTURES`) pin them further.
- FM's French uses "Exceptionnel" and its Russian "Превосходно" for both Outstanding and Elite staff
  ratings, so French and Russian staff exports read Elite as Outstanding (18.5 instead of 20); nothing
  in the export tells them apart.
- Only values the app calculates with are translated (positions, money, staff ratings, yes/no,
  squad status). Foot strength, dates, personality and club names are shown as exported.
- Turkish writes position sides with up to two letters ("SğSlM" is RLC); the longest known code is
  read first.
- FM's Chinese and Japanese put zero-width spaces inside words (U+200B); they are dropped. Their staff
  ratings and yes/no words are taken as the exports write them (`EXACT` in the script).
- The Squad views have no local exports yet, except Chinese, Japanese, Arabic, Russian, Greek, Turkish,
  Portuguese, Polish, Dutch, Latin American Spanish and Indonesian exports of FM's default Squad view (`fixtures/<code>/squad-overview.csv`), which confirm their injury
  codes (受伤, 故障, إصابة) and bench spots ("补1", "交 1", "بديل 1"). Their headers, squad statuses and positions are pinned
  from screenshots of FM's Squad screen in each language (`SQUAD_HEADERS` and `STATUSES` in the
  script), and bench spots in any language ("S1", "E1", "R1", Danish "U") read as the bench. Not
  confirmed by a real export yet: the injury code in the Info column (from FM's one "Inj" string)
  and the Time Missed wording ("9 days"), which other languages may write differently.
