/**
 * What the desktop build has on disk, and which requests it answers (app-origin.ts serves them
 * without the local server). No Electron imports, so it is unit-tested.
 */
import { readFileSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { resolveLocale } from "@scoutreporter/ui/i18n/locales";
import { splitLocale } from "@scoutreporter/ui/i18n/paths";

/**
 * The headers that pick the pages' language. Chromium sends neither cookies nor Accept-Language on a
 * custom scheme, so the app adds them: the language chosen in the header (kept in the app's
 * settings) as next-intl's NEXT_LOCALE cookie, and Windows' preferred languages.
 */
export interface LanguageHeaders {
  /** The chosen language code, or null to follow Windows. */
  language: () => string | null;
  /** Windows' preferred languages, most preferred first ("fr-FR", "en-US"). */
  systemLanguages: () => string[];
}

/** What the build has on disk: its .next folder, and the pages prerendered there ("/en/players"). */
export interface BuiltPages {
  nextDir: string;
  routes: Set<string>;
}

/**
 * The pages the build prerendered once and never revalidates, from Next's prerender manifest. Null
 * when there is none (next dev): then every request goes to the server.
 */
export function readBuiltPages(nextDir: string): BuiltPages | null {
  try {
    const manifest = JSON.parse(readFileSync(join(nextDir, "prerender-manifest.json"), "utf8")) as {
      routes: Record<string, { initialRevalidateSeconds?: number | false }>;
    };
    const routes = Object.entries(manifest.routes)
      .filter(([, r]) => r.initialRevalidateSeconds === false)
      .map(([route]) => route);
    return { nextDir, routes: new Set(routes) };
  } catch {
    return null;
  }
}

/** Next's own headers on a request for page data (client navigation, prefetch) rather than the HTML. */
const DATA_REQUEST_HEADERS = ["rsc", "next-router-prefetch", "next-router-segment-prefetch", "next-router-state-tree", "next-action"];

const IMMUTABLE = "public, max-age=31536000, immutable";

/**
 * The file on disk that answers `request`, if there is one: Next's static files, and the HTML of a
 * prerendered page in the language the server would pick (the same file it would send: proxy.ts
 * rewrites /players to /<language>/players, and the language comes from the same inputs).
 */
export function builtFile(
  built: BuiltPages,
  pathname: string,
  headers: Headers,
  lang: LanguageHeaders,
): { file: string; contentType?: string; cacheControl?: string } | null {
  let decoded: string;
  try {
    decoded = decodeURIComponent(pathname);
  } catch {
    return null;
  }
  if (decoded.startsWith("/_next/static/")) {
    const root = resolve(built.nextDir, "static");
    const file = resolve(root, decoded.slice("/_next/static/".length));
    return file.startsWith(root + sep) ? { file, cacheControl: IMMUTABLE } : null;
  }
  if (DATA_REQUEST_HEADERS.some((h) => headers.has(h))) return null;
  const path = decoded.length > 1 && decoded.endsWith("/") ? decoded.slice(0, -1) : decoded;
  const { locale, path: rest } = splitLocale(path);
  const chosen = locale ?? resolveLocale(lang.language(), lang.systemLanguages().join(","));
  const route = `/${chosen}${rest === "/" ? "" : rest}`;
  if (!built.routes.has(route)) return null;
  return { file: join(built.nextDir, "server", "app", `${route}.html`), contentType: "text/html; charset=utf-8" };
}

