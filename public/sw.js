// Minimal installable PWA Service Worker (NFR-02, design-notes.md §7).
// openDX intentionally has no offline mode and never caches private HTML, JSON, or signed receipt URLs.

self.addEventListener('install', () => {
    self.skipWaiting();
});

self.addEventListener('activate', (event) => {
    event.waitUntil(self.clients.claim());
});
