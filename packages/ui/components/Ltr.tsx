import type { ReactNode } from "react";

/*
 * FM's position codes ("AM (RL)", "D (C)") read left to right in every language. Inside right-to-left
 * text the bidi algorithm would move their closing bracket to the wrong end, so they are isolated as
 * left-to-right runs: `<Ltr>` in markup, `ltr()` inside a translated message's argument.
 */

/** Shows `children` as an isolated left-to-right run. */
export function Ltr({ children }: { children: ReactNode }) {
  return <bdi dir="ltr">{children}</bdi>;
}

/** `text` wrapped in Unicode left-to-right isolate marks (LRI ... PDI), for plain-string contexts. */
export function ltr(text: string): string {
  return text ? `\u2066${text}\u2069` : text;
}
