import assert from "node:assert/strict";
import test from "node:test";
import { NextRequest } from "next/server";
import { proxy } from "./proxy";

/** Next enables this flag for proxy requests when skipProxyUrlNormalize is set. */
function withoutUrlNormalize(fn: () => void) {
  const normalize = process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE;
  process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE = "true";
  try {
    fn();
  } finally {
    if (normalize === undefined) delete process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE;
    else process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE = normalize;
  }
}

test("a prefixed URL is served as it is, and its language is remembered", () => {
  withoutUrlNormalize(() => {
    const request = new NextRequest("http://127.0.0.1:3010/es/players?pos=DR", {
      headers: { cookie: "NEXT_LOCALE=fr" },
    });
    const response = proxy(request);
    assert.equal(response.headers.get("x-middleware-rewrite"), null);
    assert.equal(response.headers.get("x-middleware-next"), "1");
    assert.equal(response.cookies.get("NEXT_LOCALE")?.value, "es");
  });
});

test("an unprefixed English URL is served from the English pages, keeping the loopback origin and query", () => {
  withoutUrlNormalize(() => {
    const response = proxy(new NextRequest("http://127.0.0.1:3010/players?pos=DR"));
    assert.equal(response.headers.get("x-middleware-rewrite"), "http://127.0.0.1:3010/en/players?pos=DR");
    const home = proxy(new NextRequest("http://127.0.0.1:3010/"));
    assert.equal(home.headers.get("x-middleware-rewrite"), "http://127.0.0.1:3010/en");
  });
});

test("an unprefixed URL redirects a visitor who chose another language", () => {
  const response = proxy(new NextRequest("https://example.com/faq", { headers: { cookie: "NEXT_LOCALE=da" } }));
  assert.equal(response.status, 307);
  assert.equal(new URL(response.headers.get("location")!).pathname, "/da/faq");
});

test("/en/... redirects to the unprefixed URL", () => {
  const response = proxy(new NextRequest("https://example.com/en/faq"));
  assert.equal(response.status, 308);
  assert.equal(new URL(response.headers.get("location")!).pathname, "/faq");
});
