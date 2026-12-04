import type { Metadata } from "next";

export const metadata: Metadata = { title: "404: This page could not be found.", robots: { index: false } };

/**
 * A URL that matches no page ([...rest]): the same message as Next's built-in 404, inside the site's
 * layout. The built-in one cannot be used here, because the root layout is app/[locale]'s.
 */
export default function NotFound() {
  return (
    <div className="flex min-h-[60vh] items-center justify-center text-ink">
      <h1 className="me-5 border-e border-line pe-6 text-2xl leading-[49px] font-medium">404</h1>
      <h2 className="text-sm leading-[49px] font-normal">This page could not be found.</h2>
    </div>
  );
}
