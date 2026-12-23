import { useEffect, useState } from "react";

import { t } from "#i18n";

export function useAdmin(socket, online, preview, change) {
  const [state, setState] = useState(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [issued, setIssued] = useState(null);
  const [copied, setCopied] = useState(false);
  const status = state?.status;
  async function send(task) {
    if (
      (task === "revoke" || (task === "generate" && status?.has_token)) &&
      !confirm(
        t("The current token will stop working for all clients. Continue?"),
      )
    )
      return;
    setError("");
    setPending(true);
    try {
      // Notifications refresh status. Only the issuing request carries a secret.
      const result = await socket.current.request({ action: "admin", task });
      if (result.token) {
        setIssued({ token: result.token, revision: result.token_revision });
        setCopied(false);
      }
    } catch (e) {
      setError(e.cause ?? e.message);
    } finally {
      setPending(false);
    }
  }
  useEffect(() => {
    if (!online || preview) {
      setIssued(null);
      return;
    }
    let current = true;
    socket.current
      .request({ action: "admin", task: "status" })
      .then((status) => {
        if (!current) return;
        setState({ status, change });
        setError(status.listen_error || "");
        if (!status.has_token) setIssued(null);
      })
      .catch((e) => {
        if (current) setError(e.cause ?? e.message);
      });
    return () => {
      current = false;
    };
  }, [online, preview, socket, change]);
  const locked = pending || !online || !status || state.change !== change;
  const ready = status?.enabled && status.has_token && !status.listen_error;
  return {
    state: status,
    error,
    setError,
    secret:
      online && issued && issued.revision === change.tokenRevision
        ? issued.token
        : "",
    hide: () => setIssued(null),
    copied,
    setCopied,
    send,
    locked,
    ready,
  };
}
