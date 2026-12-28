self.addEventListener("activate", event => event.waitUntil(self.clients.claim()));
self.addEventListener("fetch", event => {
  if (event.request.url === new URL("stored", self.registration.scope).href) {
    event.respondWith(caches.open("yukon").then(cache => cache.match("stored")));
  }
});
