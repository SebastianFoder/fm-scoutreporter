"use client";

import { useEffect, useRef, useState, useTransition, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { useRouter } from "next/navigation";
import { useLocale, useTranslations } from "next-intl";
import { Check, ChevronDown } from "lucide-react";
import { Flag } from "./Flag";
import { LOCALES, LOCALE_COOKIE, LOCALE_INFO, isLocale, type Locale } from "../i18n/locales";
import { localizePath, stripLocale } from "../i18n/paths";
import { useDesktop } from "../desktop/DesktopProvider";
import { DESKTOP_BUILD } from "../desktop/target";
import { trackEvent } from "./LocaleAnalytics";

/**
 * The menu's id, for aria-controls. One picker per page (the header), so a fixed id: unlike
 * useId(), it can't differ between the server render and hydration.
 */
const MENU_ID = "language-menu";

/** A year: the choice should outlast the session. */
const COOKIE_MAX_AGE = 60 * 60 * 24 * 365;

function saveLocale(locale: Locale) {
  document.cookie = `${LOCALE_COOKIE}=${locale}; path=/; max-age=${COOKIE_MAX_AGE}; samesite=lax`;
}

/**
 * The menu's order: languages in the Latin alphabet A to Z by their own names, then the other
 * scripts (Greek, Cyrillic, Arabic, then Japanese, Korean and Chinese). The grid fills column by
 * column, so on a wide screen the third column is the non-Latin scripts.
 */
const MENU_ORDER: readonly Locale[] = (() => {
  const scripts: readonly Locale[] = ["el", "ru", "ar", "ja", "ko", "zh"];
  const latin = LOCALES.filter((l) => !scripts.includes(l)).sort((a, b) =>
    (LOCALE_INFO[a].short ?? LOCALE_INFO[a].name).localeCompare(LOCALE_INFO[b].short ?? LOCALE_INFO[b].name, "en"),
  );
  return [...latin, ...scripts];
})();

/** Rows for `columns` columns: the grid is filled top to bottom, then the next column. */
const rowsFor = (columns: number) => Math.ceil(MENU_ORDER.length / columns);

/**
 * Arrow keys in the menu's column-filled grid: up/down step one language, left/right a column
 * (mirrored on right-to-left pages), Home/End the first and last. Returns the index to focus, or
 * null for other keys.
 */
function gridMove(key: string, index: number, count: number, rows: number, rtl: boolean): number | null {
  const row = index % rows;
  const across = (d: number) => (index + d >= 0 && index + d < count ? index + d : index);
  switch (key) {
    case "ArrowDown":
      return row < rows - 1 && index + 1 < count ? index + 1 : index;
    case "ArrowUp":
      return row > 0 ? index - 1 : index;
    case "ArrowRight":
      return across(rtl ? -rows : rows);
    case "ArrowLeft":
      return across(rtl ? rows : -rows);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

/**
 * The language menu in the site header: the current language's flag, opening a grid of the
 * languages by their own names (3 columns, 2 on phones). On the website the language is in the URL (/da/players), so
 * choosing one updates the current URL and refreshes the translations; the cookie remembers it for
 * unprefixed links (apps/web/proxy.ts). The desktop app's URLs carry no language and its
 * scoutreporter:// pages can't hold cookies, so there the choice is saved in the app's settings,
 * the app sends the cookie (apps/desktop/src/app-origin.ts) and the page re-renders in place.
 */
export function LanguagePicker() {
  const t = useTranslations("chrome.language");
  const current = useLocale();
  const active: Locale = isLocale(current) ? current : "en";
  const router = useRouter();
  const desktop = useDesktop();
  const [pending, startTransition] = useTransition();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLUListElement>(null);

  const items = () => Array.from(menu.current?.querySelectorAll<HTMLButtonElement>("[role=menuitemradio]") ?? []);

  /** Close, and give focus back to the button when the menu had it (Escape, choosing by keyboard). */
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.current?.focus();
  };

  // Opening puts focus on the current language, so the arrow keys start from there.
  useEffect(() => {
    if (open) items()[MENU_ORDER.indexOf(active)]?.focus();
  }, [open, active]);

  useEffect(() => {
    if (!open) return;
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close(root.current?.contains(document.activeElement) ?? false);
    };
    document.addEventListener("pointerdown", onPointer);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointer);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const onMenuKey = (e: ReactKeyboardEvent<HTMLUListElement>) => {
    if (e.key === "Tab") {
      setOpen(false);
      return;
    }
    const list = items();
    const index = list.indexOf(document.activeElement as HTMLButtonElement);
    const style = getComputedStyle(e.currentTarget);
    const rows = rowsFor(style.gridTemplateColumns.split(" ").length);
    const next = gridMove(e.key, Math.max(0, index), list.length, rows, style.direction === "rtl");
    if (next === null) return;
    e.preventDefault();
    list[next]?.focus();
  };

  const choose = (locale: Locale) => {
    close(true);
    if (locale === active) return;
    saveLocale(locale);
    trackEvent("language", { from: active, to: locale });
    if (desktop) {
      void desktop.updateSettings({ language: locale }).then(() => startTransition(() => router.refresh()));
    } else if (DESKTOP_BUILD) {
      startTransition(() => router.refresh());
    } else {
      const { pathname, search, hash } = window.location;
      const href = `${localizePath(stripLocale(pathname), locale)}${search}${hash}`;
      // A full page load, not router.replace + router.refresh: the refresh could still fetch the old
      // URL (/fr/players), whose response sets the cookie back to French, so the next unprefixed link
      // (/squad) was sent to /fr/squad. A load also gives the page its new lang and dir. Imports are
      // kept in the browser's storage, so nothing is lost.
      window.location.replace(href);
    }
  };

  return (
    <div ref={root} className="relative">
      <button
        ref={button}
        type="button"
        onClick={() => setOpen((o) => !o)}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" && !open) {
            e.preventDefault();
            setOpen(true);
          }
        }}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={MENU_ID}
        aria-label={t("label", { language: LOCALE_INFO[active].name })}
        title={t("title")}
        className={[
          "btn h-8 gap-1 px-2 text-[13px] font-medium text-on-chrome/80 hover:bg-on-chrome/10 hover:text-on-chrome",
          pending ? "opacity-60" : "",
        ].join(" ")}
      >
        <Flag code={LOCALE_INFO[active].flag} />
        <ChevronDown className="h-3.5 w-3.5" aria-hidden />
      </button>
      {open && (
        <ul
          ref={menu}
          id={MENU_ID}
          role="menu"
          aria-label={t("title")}
          onKeyDown={onMenuKey}
          className="fixed inset-x-2 top-12 z-50 mt-1 grid max-h-[calc(100dvh-4rem)] sm:absolute sm:inset-x-auto sm:end-0 sm:top-full sm:w-[33rem] grid-flow-col grid-cols-2 grid-rows-(--rows-2) gap-x-1 overflow-y-auto rounded-md border border-line bg-surface p-1.5 text-sm text-ink shadow-lg sm:grid-cols-3 sm:grid-rows-(--rows-3)"
          style={{ "--rows-2": `repeat(${rowsFor(2)}, auto)`, "--rows-3": `repeat(${rowsFor(3)}, auto)` } as CSSProperties}
        >
          {MENU_ORDER.map((locale) => {
            const selected = locale === active;
            return (
              <li key={locale} role="none">
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={selected}
                  tabIndex={selected ? 0 : -1}
                  lang={locale}
                  title={LOCALE_INFO[locale].short ? LOCALE_INFO[locale].name : undefined}
                  onClick={() => choose(locale)}
                  className={[
                    "flex w-full min-w-0 items-center gap-2.5 rounded px-2.5 py-1.5 text-start outline-none hover:bg-ink/5 focus-visible:bg-ink/5 focus-visible:ring-2 focus-visible:ring-accent/60",
                    selected ? "bg-accent/10 font-semibold" : "",
                  ].join(" ")}
                >
                  <Flag code={LOCALE_INFO[locale].flag} />
                  <span className="min-w-0 flex-1 truncate">{LOCALE_INFO[locale].short ?? LOCALE_INFO[locale].name}</span>
                  {selected && <Check className="h-4 w-4 shrink-0 text-accent" aria-hidden />}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
