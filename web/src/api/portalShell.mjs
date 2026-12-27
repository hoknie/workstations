const cacheName = "workstation-portal-shell";
let generation = 0;

export async function prepareShell() {
  if (!navigator.serviceWorker || !window.caches) return;
  const current = ++generation;
  await navigator.serviceWorker.register("/portal-worker.js");
  await navigator.serviceWorker.ready;
  if (current !== generation) return;
  const cache = await caches.open(cacheName);
  if (current === generation)
    await cache.addAll(["/", "/portal.js", "/portal.css"]);
}

export function discardShell() {
  generation++;
  window.caches?.delete(cacheName).catch(() => {});
}
