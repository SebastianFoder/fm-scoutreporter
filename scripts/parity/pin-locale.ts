/**
 * Imported before the core: collators created without a locale use "en" (ICU root order), whatever
 * the machine's locale is. The website's `compareNames` uses the browser's locale; the Rust core
 * always sorts in root order, so that is the order the parity test compares.
 */
const NativeCollator = Intl.Collator;

function PinnedCollator(locales?: string | string[], options?: Intl.CollatorOptions): Intl.Collator {
  return new NativeCollator(locales ?? "en", options);
}
PinnedCollator.prototype = NativeCollator.prototype;
PinnedCollator.supportedLocalesOf = NativeCollator.supportedLocalesOf;

Intl.Collator = PinnedCollator as unknown as typeof Intl.Collator;

const nativeLocaleCompare = String.prototype.localeCompare;
String.prototype.localeCompare = function (that: string, locales?: string | string[], options?: Intl.CollatorOptions) {
  return nativeLocaleCompare.call(this, that, locales ?? "en", options);
};

export {};
