import { notFound } from "next/navigation";

/**
 * Any other URL: the 404 page inside the site's layout (header, footer, language). Without this,
 * a URL that matches no page would get Next's bare 404, because the root layout is app/[locale]'s.
 */
export default function CatchAll() {
  notFound();
}
