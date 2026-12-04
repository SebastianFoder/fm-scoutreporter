import type { Metadata, Viewport } from "next";
import type { CSSProperties } from "react";
import { Link } from "@scoutreporter/ui/i18n/navigation";
import Script from "next/script";
import { Sofia_Sans, Sofia_Sans_Semi_Condensed } from "next/font/google";
import "@scoutreporter/ui/styles/globals.css";
import { AttributeColorProvider } from "@scoutreporter/ui/components/AttributeColorConfig";
import { WeightProvider } from "@scoutreporter/ui/components/WeightConfig";
import { PlayersDataProvider } from "@scoutreporter/ui/components/PlayersDataProvider";
import { StaffDataProvider } from "@scoutreporter/ui/components/StaffDataProvider";
import { SquadDataProvider } from "@scoutreporter/ui/components/SquadDataProvider";
import { HighlightedAttributesProvider } from "@scoutreporter/ui/components/HighlightedAttributesConfig";
import { SiteHeader } from "@scoutreporter/ui/components/SiteHeader";
import { DesktopProvider } from "@scoutreporter/ui/desktop/DesktopProvider";
import { PlayerPanelProvider } from "@scoutreporter/ui/components/PlayerPanel";
import { SettingsProvider } from "@scoutreporter/ui/components/Settings";
import { DESKTOP_BUILD } from "@scoutreporter/ui/desktop/target";
import { DesktopAnalytics } from "@scoutreporter/ui/desktop/DesktopAnalytics";
import { NextIntlClientProvider } from "next-intl";
import { notFound } from "next/navigation";
import { getMessages, getTranslations, setRequestLocale } from "next-intl/server";
import { clientMessages } from "@scoutreporter/ui/i18n/messages";
import { UMAMI_BEFORE_SEND, UMAMI_SRC, UMAMI_WEBSITE_ID, umamiBeforeSendScript } from "@scoutreporter/core/analytics/umami";
import { DEFAULT_LOCALE, LOCALES, isLocale, localeDir } from "@scoutreporter/ui/i18n/locales";
import { localizePath } from "@scoutreporter/ui/i18n/paths";
import { LocaleAnalytics } from "@scoutreporter/ui/components/LocaleAnalytics";
import { themeBootScript } from "@scoutreporter/core/themes";
import {
  AUTHOR,
  SITE_DESCRIPTION,
  SITE_KEYWORDS,
  SITE_NAME,
  SITE_TITLE,
  SHARE_IMAGE,
  SITE_URL,
  localeAlternates,
  paramsLocale,
  ogLocale,
} from "@/lib/site";

/* Sofia Sans: a UI face with sporty proportions and good tabular figures.
   The semi-condensed cut is used for table headers and section titles. */
const ui = Sofia_Sans({
  variable: "--font-ui",
  subsets: ["latin", "latin-ext", "cyrillic", "greek"],
});

const uiCondensed = Sofia_Sans_Semi_Condensed({
  variable: "--font-ui-condensed",
  subsets: ["latin", "latin-ext", "cyrillic", "greek"],
});

const baseMetadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: {
    default: SITE_TITLE,
    template: `%s | ${SITE_NAME}`,
  },
  description: SITE_DESCRIPTION,
  applicationName: SITE_NAME,
  keywords: SITE_KEYWORDS,
  category: "games",
  authors: [{ name: AUTHOR.name, url: AUTHOR.url }],
  creator: AUTHOR.name,
  publisher: AUTHOR.name,
  openGraph: {
    type: "website",
    siteName: SITE_NAME,
    url: "/",
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
  },
  twitter: {
    card: "summary_large_image",
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
    creator: AUTHOR.twitter,
  },
  robots: {
    index: true,
    follow: true,
    googleBot: { index: true, follow: true, "max-image-preview": "large", "max-snippet": -1 },
  },
  formatDetection: { telephone: false, email: false, address: false },
};

/**
 * The site's title and description (the home page's, and the default for any page without its own),
 * its canonical and hreflang alternates, and Open Graph locale, in the request's language.
 */
export async function generateMetadata({ params }: LocaleProps): Promise<Metadata> {
  const locale = await paramsLocale(params);
  const t = await getTranslations({ locale, namespace: "meta.site" });
  const title = t("title");
  const description = t("description");
  return {
    ...baseMetadata,
    title: { default: title, template: `%s | ${SITE_NAME}` },
    description,
    alternates: localeAlternates("/", locale),
    openGraph: {
      ...baseMetadata.openGraph,
      title,
      description,
      locale: ogLocale(locale),
      url: localizePath("/", locale),
      images: [SHARE_IMAGE],
    },
    twitter: { ...baseMetadata.twitter, title, description, images: [SHARE_IMAGE] },
  };
}

/** Applies the visitor's theme before the first paint (no light flash on a dark page). */
const THEME_BOOT_SCRIPT = themeBootScript();

/** Languages whose URLs have a prefix (/da/...): Umami counts /da/players as /players. */
const UMAMI_SCRIPT = umamiBeforeSendScript(LOCALES.filter((l) => l !== DEFAULT_LOCALE));

export const viewport: Viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#f3f5f6" },
    { media: "(prefers-color-scheme: dark)", color: "#162232" },
  ],
};

const FOOTER_LINKS = [
  { href: "/how-to-use", label: "setupGuide" },
  { href: "/faq", label: "faq" },
  { href: "/compare", label: "compare" },
] as const;

/** Sebastian Foder's project hub: serves the footer breadcrumb (`/badge.js`) and its live status. */
const PROJECT_HUB_ORIGIN = "https://sebastianfoder.com";
/** Breadcrumb highlight: the footer's ink color, not its muted text. */
const PROJECT_HUB_STYLE = { "--sf-hub-hi": "var(--color-ink)" } as CSSProperties;

/**
 * Every page is built ahead of time in every language: the URL's language is this segment
 * (proxy.ts rewrites /players to /en/players and /da/players stays as it is), not a request header,
 * so the pages can be served from the CDN instead of rendered per request.
 */
export function generateStaticParams() {
  return LOCALES.map((locale) => ({ locale }));
}

type LocaleProps = { params: Promise<{ locale: string }> };

export default async function RootLayout({
  children,
  params,
}: Readonly<LocaleProps & { children: React.ReactNode }>) {
  const { locale } = await params;
  if (!isLocale(locale)) notFound();
  setRequestLocale(locale);
  const messages = await getMessages();
  const t = await getTranslations("chrome.footer");
  return (
    // The theme script sets data-theme and the theme's colours on <html> before React hydrates.
    <html lang={locale === "en" ? "en-GB" : locale === "zh" ? "zh-CN" : locale} dir={localeDir(locale)} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_BOOT_SCRIPT }} />
      </head>
      <body className={`${ui.variable} ${uiCondensed.variable} antialiased`}>
        {/* Only the client namespaces go to the browser; page copy is rendered on the server. */}
        <NextIntlClientProvider locale={locale} messages={clientMessages(messages)}>
        <AttributeColorProvider>
          <WeightProvider>
            <PlayersDataProvider>
              <StaffDataProvider>
                <SquadDataProvider>
                  <HighlightedAttributesProvider>
                    {/* Desktop app only: scanning FM and stored scans. A pass-through on the website. */}
                    <DesktopProvider>
                    {/* Desktop app only: its own Umami site, behind the usage stats setting. */}
                    {DESKTOP_BUILD && <DesktopAnalytics />}
                    {/* The page language as the Umami session's "locale" (page views drop the /da prefix). */}
                    <LocaleAnalytics />
                    {/* Clicking a player opens them in a side panel (PlayerLink). */}
                    <PlayerPanelProvider>
                    {/* Settings (the gear in the header): weights, columns, look, and the desktop app's own. */}
                    <SettingsProvider>
                    <div className="flex min-h-screen flex-col">
                      <SiteHeader />
                      <main className="flex-1">{children}</main>
                      <footer className="border-t border-line">
                        <div className="mx-auto flex max-w-7xl flex-wrap items-start justify-between gap-x-6 gap-y-2 px-5 py-4 text-[13px] text-muted">
                          {/* Breadcrumb to Sebastian Foder's other projects, from sebastianfoder.com/badge.js. */}
                          <sf-hub project="fm-scouting" style={PROJECT_HUB_STYLE} />
                          <nav aria-label="Footer" className="flex flex-wrap items-center gap-x-4 gap-y-1">
                            {FOOTER_LINKS.map((l) => (
                              <Link key={l.href} href={l.href} className="link">
                                {t(l.label)}
                              </Link>
                            ))}
                            <a href={AUTHOR.url} target="_blank" rel="noreferrer" className="link">
                              GitHub
                            </a>
                            <a href="https://x.com/F1ngs" target="_blank" rel="noreferrer" className="link">
                              Twitter
                            </a>
                          </nav>
                        </div>
                      </footer>
                      <Script src={`${PROJECT_HUB_ORIGIN}/badge.js`} strategy="lazyOnload" />
                    </div>
                    </SettingsProvider>
                    </PlayerPanelProvider>
                    </DesktopProvider>
                  </HighlightedAttributesProvider>
                </SquadDataProvider>
              </StaffDataProvider>
            </PlayersDataProvider>
          </WeightProvider>
        </AttributeColorProvider>
        </NextIntlClientProvider>
        {/* Self-hosted Umami analytics for the website (the desktop app's is DesktopAnalytics). data-domains
            skips localhost and Vercel previews; client-side navigations are tracked by the script itself. */}
        {/* Both builds: before every send, player IDs in the URL become [id] (one /players/[id] row) and
            the language prefix is dropped (/da/players counts as /players). */}
        <Script id="umami-before-send" strategy="beforeInteractive">
          {UMAMI_SCRIPT}
        </Script>
        {!DESKTOP_BUILD && (
          <Script
            src={UMAMI_SRC}
            data-website-id={UMAMI_WEBSITE_ID}
            data-domains="fmscouting.sebastianfoder.com"
            data-before-send={UMAMI_BEFORE_SEND}
            strategy="afterInteractive"
          />
        )}
      </body>
    </html>
  );
}
