import { t } from "#i18n";

import { rememberOffline } from "#model/portal";
import { PortalErrorCode } from "#model/portalTypes";

const base = "/api/portal";
const tokenKey = "portal.token";
const returnKey = "portal.returnPath";

export function repeatLogin() {
  sessionStorage.setItem(returnKey, location.pathname);
  location.replace("/api/portal/login");
}
export function credentials() {
  const params = new URLSearchParams(location.hash.slice(1));
  const key = params.get("token");
  if (location.hash)
    history.replaceState(null, "", location.pathname + location.search);
  if (key || params.has("login_failed")) {
    const path = sessionStorage.getItem(returnKey);
    sessionStorage.removeItem(returnKey);
    if (key && path && /^\/(administration|settings|org|w)(\/|$)/.test(path)) {
      history.replaceState(null, "", path);
    }
  }
  const pair = params.get("pair");
  if (pair) forgetToken();
  if (key) {
    if (key !== sessionStorage.getItem(tokenKey)) forgetToken();
    sessionStorage.setItem(tokenKey, key);
  }
  return {
    token: key || sessionStorage.getItem(tokenKey) || "",
    pair,
    bootstrap: params.get("bootstrap"),
    invite: params.get("invite"),
  };
}
export function forgetToken() {
  sessionStorage.removeItem(tokenKey);
  rememberOffline(null);
}

async function readStatusStream(body, onSnapshot) {
  const reader = body.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) throw Error(t("state.offline"));
      buffer += value;
      let end;
      while ((end = buffer.indexOf("\n")) >= 0) {
        const frame = JSON.parse(buffer.slice(0, end));
        buffer = buffer.slice(end + 1);
        if (frame.complete) return frame.complete;
        if (!Array.isArray(frame.partial?.services))
          throw Error(t("state.offline"));
        onSnapshot(frame.partial);
      }
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
}

export function portalApi(token, onDenied) {
  return async function request(path, body, options = {}) {
    const response = await fetch(base + path, {
      method: options.method || (body === undefined ? "GET" : "POST"),
      credentials: "same-origin",
      mode: "same-origin",
      // WebKit otherwise sends Origin: null on POST under the page's no-referrer policy.
      referrerPolicy: "same-origin",
      redirect: "error",
      cache: "no-store",
      headers: {
        ...(options.onSnapshot ? { Accept: "application/x-ndjson" } : {}),
        ...(options.passive ? { "X-Portal-Passive": "1" } : {}),
        ...(token ? { Authorization: "Bearer " + token } : {}),
        ...(body === undefined ? {} : { "Content-Type": "application/json" }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: options.signal,
    }).catch((error) => {
      if (options.signal?.aborted) throw error;
      throw Object.assign(new Error(t("state.offline")), { unavailable: true });
    });
    if (response.status === 401) onDenied?.();
    if (response.ok && options.binary) return response.blob();
    if (
      response.ok &&
      options.onSnapshot &&
      response.headers.get("content-type")?.startsWith("application/x-ndjson")
    )
      return readStatusStream(response.body, options.onSnapshot);
    const payload = await response.json().catch(() => null);
    if (!response.ok) {
      const details = payload?.error;
      throw Object.assign(
        new Error(
          typeof details === "string" ? t(details) : t("portal.requestFailed"),
        ),
        {
          status: response.status,
          unavailable: response.status >= 500,
          reauth:
            response.status === 403 &&
            payload?.code === PortalErrorCode.ReauthRequired,
          cause: typeof details === "object" ? details : undefined,
        },
      );
    }
    return payload;
  };
}
export function refreshSocket(token, refresh, retryLimit = 60) {
  let closed = false,
    retry,
    connection,
    delay = 1000;
  function open() {
    const url = new URL("/ws/portal", location.href);
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = (connection = new WebSocket(url));
    ws.onopen = () => {
      if (!closed) ws.send(JSON.stringify({ token }));
    };
    ws.onmessage = ({ data }) => {
      if (!closed && ["expired", "refresh"].includes(JSON.parse(data).event)) {
        delay = 1000;
        refresh();
      }
    };
    ws.onclose = () => {
      if (!closed) {
        retry = setTimeout(open, delay);
        delay = Math.min(delay * 2, retryLimit * 1000);
      }
    };
  }
  open();
  return () => {
    closed = true;
    clearTimeout(retry);
    connection?.close();
  };
}
export function download(blob, name) {
  const anchor = document.createElement("a");
  anchor.href = URL.createObjectURL(blob);
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(anchor.href), 1000);
}
