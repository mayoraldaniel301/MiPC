self.addEventListener('install', e => self.skipWaiting())
self.addEventListener('fetch', e => { if (!e.request.url.includes('/api/')) e.respondWith(fetch(e.request).catch(() => caches.match('/'))) })
