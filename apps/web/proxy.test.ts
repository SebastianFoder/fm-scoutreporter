import assert from "node:assert/strict";
import test from "node:test";
import { NextRequest } from "next/server";
import { LOCALE_HEADER } from "./i18n/header";
import { proxy } from "./proxy";

test("locale rewrites keep the loopback origin, query, and language from the URL", () => {
  // Next enables this flag for proxy requests when skipProxyUrlNormalize is set.
  const normalize = process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE;
  process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE = "true";
  try {
    const request = new NextRequest("http://127.0.0.1:3010/es/players?pos=DR", {
      headers: { cookie: "NEXT_LOCALE=fr" },
    });
    const response = proxy(request);
    assert.equal(response.headers.get("x-middleware-rewrite"), "http://127.0.0.1:3010/players?pos=DR");
    assert.equal(response.headers.get(`x-middleware-request-${LOCALE_HEADER}`), "es");
    assert.equal(response.cookies.get("NEXT_LOCALE")?.value, "es");
  } finally {
    if (normalize === undefined) delete process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE;
    else process.env.__NEXT_NO_MIDDLEWARE_URL_NORMALIZE = normalize;
  }
});
