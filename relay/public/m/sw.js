// プッシュ通知を出す。本文は botnessd が端末の鍵で暗号化した {title, body}（ブラウザが復号して渡す）
self.addEventListener("push", (e) => {
  let d = {};
  try {
    d = e.data ? e.data.json() : {};
  } catch {}
  e.waitUntil(self.registration.showNotification(d.title || "botness", { body: d.body || "", icon: "icon-192.png" }));
});

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  e.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((w) => (w.length ? w[0].focus() : self.clients.openWindow("./"))),
  );
});
