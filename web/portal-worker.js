// Only the public shell can be served offline. Session and API traffic always
// bypass the worker, including requests with a bearer token.
const pages = new Set(/* PORTAL_PAGES */ []);
self.addEventListener("activate", (event) =>
  event.waitUntil(self.clients.claim()),
);
self.addEventListener("fetch", (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (
    request.method !== "GET" ||
    url.origin !== self.location.origin ||
    request.headers.has("Authorization")
  )
    return;
  const navigation =
    request.mode === "navigate" && pages.has(url.pathname.split("/")[1]);
  if (!navigation && !["/portal.js", "/portal.css"].includes(url.pathname))
    return;
  const fallback = () =>
    caches.match(navigation ? "/" : url.pathname, {
      cacheName: "workstation-portal-shell",
    });
  event.respondWith(
    fetch(request).then(
      async (response) =>
        response.status >= 500 ? ((await fallback()) ?? response) : response,
      async () => (await fallback()) ?? Response.error(),
    ),
  );
});
