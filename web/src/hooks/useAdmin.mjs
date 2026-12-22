import { useEffect, useState } from "react";

import { t } from "#i18n";

export function useAdmin(socket, online, preview) {
  const [state, setState] = useState(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [secret, setSecret] = useState("");
  const [copied, setCopied] = useState(false);
  async function send(task) {
    if (
      (task === "revoke" || (task === "generate" && state?.has_token)) &&
      !confirm(
        t("The current token will stop working for all clients. Continue?"),
      )
    )
      return;
    setError("");
    setPending(true);
    try {
      const { token, ...status } = await socket.current.request({
        action: "admin",
        task,
      });
      setState(status);
      setError(status.listen_error || "");
      if (token || task === "revoke") {
        setSecret(token || "");
        setCopied(false);
      }
    } catch (e) {
      setError(e.cause ?? e.message);
    } finally {
      setPending(false);
    }
  }
  useEffect(() => {
    if (online && !preview) send("status");
  }, [online, preview]);
  const locked = pending || !online || !state;
  const ready = state?.enabled && state.has_token && !state.listen_error;
  return {
    state,
    error,
    setError,
    secret,
    setSecret,
    copied,
    setCopied,
    send,
    locked,
    ready,
  };
}
