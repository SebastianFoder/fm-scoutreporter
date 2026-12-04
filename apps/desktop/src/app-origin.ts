/**
 * The address the app's pages are shown at: scoutreporter://app, the same on every start.
 *
 * The pages are served by a local Next server on a random free port (server.ts). The browser keeps
 * localStorage and IndexedDB per origin, port included, so if the window loaded the pages from that
 * port, weights, highlights, formations and the theme would start empty on every launch (and after
 * every update). The window loads scoutreporter://app instead, and every request to it is passed
 * on to the local server: the origin, and with it everything the pages store, stays put.
 *
 * Except what is on disk already: the pages are built ahead of time (apps/web/app/[locale]), so a
 * page's HTML and Next's static files are read straight from the build. That is what lets the
 * window show the app before the local server has started (a third of a second warm, seconds on
 * a cold start), and it saves a hop for every script.
 */
import { pathToFileURL } from "node:url";
import { net, protocol } from "electron";
import { builtFile, type BuiltPages, type LanguageHeaders } from "./built-pages";

export const APP_SCHEME = "scoutreporter";
export const APP_ORIGIN = `${APP_SCHEME}://app`;

/** Before the app is ready: let the scheme behave like https (storage, fetch, secure context). */
export function registerAppScheme() {
  protocol.registerSchemesAsPrivileged([
    {
      scheme: APP_SCHEME,
      privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true, stream: true, codeCache: true },
    },
  ]);
}

/** Statuses whose response must not have a body. */
const NO_BODY = new Set([101, 204, 205, 304]);


/**
 * Serve every scoutreporter://app request: from disk when the build has the answer (`built`),
 * otherwise from the local server at `backend` (http://127.0.0.1:port), once it is up. Every
 * response gets the pages' Content Security Policy.
 */
export function serveAppScheme(backend: Promise<string>, csp: string, lang: LanguageHeaders, built: BuiltPages | null) {
  protocol.handle(APP_SCHEME, async (request) => {
    const url = new URL(request.url);
    if (url.host !== "app") return new Response("Not found", { status: 404 });
    if (built && (request.method === "GET" || request.method === "HEAD")) {
      const local = builtFile(built, url.pathname, request.headers, lang);
      if (local) {
        try {
          const res = await net.fetch(pathToFileURL(local.file).href);
          if (res.ok) {
            const answer = new Headers({ "Content-Security-Policy": csp });
            answer.set("Content-Type", local.contentType ?? res.headers.get("content-type") ?? "application/octet-stream");
            if (local.cacheControl) answer.set("Cache-Control", local.cacheControl);
            return new Response(request.method === "HEAD" ? null : res.body, { status: 200, headers: answer });
          }
        } catch {
          // not on disk after all: the server answers
        }
      }
    }
    const hasBody = request.method !== "GET" && request.method !== "HEAD";
    // Fonts (and anything else fetched in CORS mode) come with Origin: scoutreporter://app. Passed
    // on, it makes net.fetch treat the request to the local server as cross-origin, and without
    // CORS headers in the answer it fails (net::ERR_FAILED): the window then fell back to a system
    // font with faked bold. The server never needs it for reading pages and files.
    const headers = new Headers(request.headers);
    if (!hasBody) headers.delete("origin");
    const language = lang.language();
    if (language) headers.set("cookie", `NEXT_LOCALE=${language}`);
    const system = lang.systemLanguages();
    if (system.length > 0) headers.set("accept-language", system.join(","));
    let res: Response;
    let origin: string;
    try {
      origin = await backend;
      res = await net.fetch(`${origin}${url.pathname}${url.search}`, {
        method: request.method,
        headers,
        body: hasBody ? request.body : undefined,
        // Streaming a request body needs this (Electron's fetch, like Node's).
        ...(hasBody && { duplex: "half" }),
      } as RequestInit);
    } catch (e) {
      console.error(`app scheme: ${request.method} ${url.pathname} failed: ${(e as Error).message}`);
      return new Response("Bad gateway", { status: 502 });
    }
    const answer = new Headers(res.headers);
    const location = answer.get("location");
    if (location?.startsWith(origin)) answer.set("location", APP_ORIGIN + location.slice(origin.length));
    answer.set("Content-Security-Policy", csp);
    return new Response(NO_BODY.has(res.status) ? null : res.body, { status: res.status, statusText: res.statusText, headers: answer });
  });
}
