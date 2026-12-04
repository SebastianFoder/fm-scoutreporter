/**
 * The tray icon of the app kept running in the background (the keepRunning setting): closing the
 * window only hides it, so opening the app again shows the same window at once instead of starting
 * Electron, the page server and the pages anew.
 */
import { Menu, Tray, nativeImage } from "electron";
import { resolveLocale, type Locale } from "@scoutreporter/ui/i18n/locales";

/** The tray menu in every language the pages have (the menu is native, so not from the messages). */
const LABELS: Record<Locale, { open: string; quit: string }> = {
  en: { open: "Open Scout Reporter", quit: "Quit" },
  fr: { open: "Ouvrir Scout Reporter", quit: "Quitter" },
  de: { open: "Scout Reporter öffnen", quit: "Beenden" },
  es: { open: "Abrir Scout Reporter", quit: "Salir" },
  "es-419": { open: "Abrir Scout Reporter", quit: "Salir" },
  pt: { open: "Abrir o Scout Reporter", quit: "Sair" },
  it: { open: "Apri Scout Reporter", quit: "Esci" },
  nl: { open: "Scout Reporter openen", quit: "Afsluiten" },
  da: { open: "Åbn Scout Reporter", quit: "Afslut" },
  sv: { open: "Öppna Scout Reporter", quit: "Avsluta" },
  nb: { open: "Åpne Scout Reporter", quit: "Avslutt" },
  pl: { open: "Otwórz Scout Reporter", quit: "Zakończ" },
  tr: { open: "Scout Reporter'ı aç", quit: "Çık" },
  el: { open: "Άνοιγμα του Scout Reporter", quit: "Έξοδος" },
  ru: { open: "Открыть Scout Reporter", quit: "Выход" },
  ar: { open: "فتح Scout Reporter", quit: "خروج" },
  id: { open: "Buka Scout Reporter", quit: "Keluar" },
  ja: { open: "Scout Reporter を開く", quit: "終了" },
  ko: { open: "Scout Reporter 열기", quit: "종료" },
  zh: { open: "打开 Scout Reporter", quit: "退出" },
};

export interface TrayActions {
  show: () => void;
  quit: () => void;
}

/** The tray icon: a click shows the window, the menu shows it or quits the app. */
export function createTray(iconFile: string, actions: TrayActions): { setLanguage: (language: string | null, system: string[]) => void; destroy: () => void } {
  const tray = new Tray(nativeImage.createFromPath(iconFile));
  tray.setToolTip("Scout Reporter");
  tray.on("click", actions.show);
  const setLanguage = (language: string | null, system: string[]) => {
    const l = LABELS[resolveLocale(language, system.join(","))];
    tray.setContextMenu(
      Menu.buildFromTemplate([
        { label: l.open, click: actions.show },
        { type: "separator" },
        { label: l.quit, click: actions.quit },
      ]),
    );
  };
  return { setLanguage, destroy: () => tray.destroy() };
}
