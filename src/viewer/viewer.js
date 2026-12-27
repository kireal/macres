(() => {
  "use strict";
  const byId = id => document.getElementById(id);
  const status = byId("status"), scale = byId("scale");
  let image = byId("image");
  const clock = document.createElement("span");
  const field = byId("link"), notice = byId("notice"), unlock = byId("unlock");
  const valid = s => /^[a-f0-9]{64}$/.test(s);
  let key = "";
  let active, timer, current;

  function release() {
    image.hidden = scale.hidden = true;
    image.removeAttribute("src");
    if (current) URL.revokeObjectURL(current);
    current = undefined;
  }
  function message(state, title, detail, locked = false) {
    release();
    status.className = "";
    status.textContent = state;
    byId("title").textContent = title;
    byId("message").textContent = detail;
    unlock.hidden = !locked;
    notice.hidden = false;
  }
  function lock(detail) {
    key = "";
    message("Locked", "Connect to MacRes", detail, true);
  }
  function signIn(candidate) {
    suspend();
    key = candidate;
    message("Connecting", "Waiting for MacRes", "Keep the MacRes window open on your Mac.");
    refresh();
  }
  function readAddress() {
    const candidate = location.hash.slice(1);
    if (location.hash) history.replaceState(null, "", "/");
    if (valid(candidate)) signIn(candidate);
    else {
      suspend();
      lock("Copy the private link from MacRes settings and paste it below.");
    }
  }
  function connect() {
    const value = field.value.trim();
    field.value = "";
    try {
      const url = new URL(value);
      if (url.origin === location.origin && url.pathname === "/" && valid(url.hash.slice(1))) {
        signIn(url.hash.slice(1));
        return;
      }
    } catch {}
    lock("Paste the entire private link for this address from MacRes settings.");
  }
  async function refresh() {
    if (!key || document.hidden || active) return;
    let delay = 1200;
    const request = new AbortController();
    active = request;
    const timeout = setTimeout(() => request.abort(), 8000);
    try {
      const response = await fetch("/frame", {
        headers: {"X-MacRes-Key": key}, signal: request.signal,
        cache: "no-store", mode: "same-origin", redirect: "error"
      });
      if (active !== request) return;
      if (response.status === 403) {
        lock("The private link is no longer valid. Copy a new one from MacRes settings.");
      } else if (response.status === 204) {
        message("Private", "Viewing paused", "MacRes is showing a private view. The dashboard will return when it closes.");
      } else if (response.status === 200 && response.headers.get("Content-Type") === "image/png") {
        const received = performance.now();
        const blob = await response.blob();
        if (active !== request) return;
        // WebKit can paint a blank frame during a src change. Leave the
        // previous image and scroll position intact until decoding finishes.
        const url = URL.createObjectURL(blob);
        const next = new Image();
        next.src = url;
        try {
          await next.decode();
          if (active !== request) return;
          next.id = image.id;
          next.alt = image.alt;
          next.className = image.className;
          next.draggable = false;
          image.replaceWith(next);
          image = next;
          if (current) URL.revokeObjectURL(current);
          current = url;
        } finally {
          if (current !== url) URL.revokeObjectURL(url);
        }
        scale.hidden = false;
        notice.hidden = true;
        status.className = "live";
        clock.textContent = " · " + new Date().toLocaleTimeString();
        status.replaceChildren("Live", clock);
        const after = Number(response.headers.get("X-MacRes-After-Ms")) || 1000;
        delay = Math.max(100, Math.ceil(Math.min(5000, after) - (performance.now() - received)));
      } else {
        message("Waiting", "Waiting for an image", "Bring MacRes forward on the Mac or make its window smaller.");
      }
    } catch {
      if (active === request) {
        message("Offline", "Reconnecting", "Check the connection and make sure the viewer is enabled on your Mac.");
        delay = 3000;
      }
    } finally {
      clearTimeout(timeout);
      if (active === request) {
        active = undefined;
        if (key && !document.hidden) timer = setTimeout(refresh, delay);
      }
    }
  }

  function suspend() {
    clearTimeout(timer);
    active?.abort();
    active = undefined;
    field.value = "";
    if (key) message("Paused", "Waiting for MacRes", "Reconnecting to the window on your Mac.");
  }
  byId("connect").onclick = connect;
  field.onkeydown = e => { if (e.key === "Enter") connect(); };
  scale.onclick = () => {
    scale.textContent = image.classList.toggle("full") ? "Fit window" : "Full size";
  };
  document.addEventListener("visibilitychange", () => document.hidden ? suspend() : refresh());
  addEventListener("pagehide", suspend);
  addEventListener("pageshow", e => { if (e.persisted) refresh(); });
  // Opening a fresh private link in this tab can change only its fragment.
  addEventListener("hashchange", readAddress);
  readAddress();
})();
