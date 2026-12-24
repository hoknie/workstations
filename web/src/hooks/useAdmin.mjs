import { useEffect, useState } from "react";

import { useConfirmation } from "#hooks/useConfirmation";

import { t } from "#i18n";

export function useAdmin(socket, online, preview, change) {
  const [state, setState] = useState(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [issued, setIssued] = useState(null);
  const [copied, setCopied] = useState(false);
  const status = state?.status;
  async function send(task, token_name, grants, ttl_seconds) {
    if (
      ((task === "revoke" && !token_name) ||
        (task === "generate" &&
          (token_name
            ? status?.tokens?.[token_name]?.issued
            : status?.has_token))) &&
      !(await confirmation.ask({
        title: t(
          "The current token will stop working for all clients. Continue?",
        ),
        label:
          task === "revoke"
            ? t("Revoke")
            : token_name
              ? t("Rotate key")
              : t("Replace token"),
        targets: token_name
          ? [{ id: token_name, name: token_name }]
          : undefined,
      }))
    )
      return;
    setError("");
    setPending(true);
    try {
      // Notifications refresh status. Only the issuing request carries a secret.
      const result = await socket.current.request({
        action: "admin",
        task,
        token_name,
        grants,
        ttl_seconds,
      });
      if (result.token) {
        setIssued({
          name: token_name,
          token: result.token,
          revision: result.token_revision,
        });
        setCopied(false);
      }
      return true;
    } catch (e) {
      setError(e.cause ?? e.message);
    } finally {
      setPending(false);
    }
  }
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    if (!online || !status) return;
    const next = Math.min(
      ...[status, ...Object.values(status.tokens ?? {})]
        .filter((entry) => entry.expires_at && !entry.expired)
        .map((entry) => entry.expires_at),
    );
    if (!Number.isFinite(next)) return;
    const timer = setTimeout(
      () => setRefresh((value) => value + 1),
      Math.min(2_147_000_000, (next - status.server_time) * 1000),
    );
    return () => clearTimeout(timer);
  }, [online, status]);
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
        setIssued((old) =>
          (
            old?.name
              ? status.tokens?.[old.name]?.active
              : status.has_token && !status.expired
          )
            ? old
            : null,
        );
      })
      .catch((e) => {
        if (current) setError(e.cause ?? e.message);
      });
    return () => {
      current = false;
    };
  }, [online, preview, socket, change, refresh]);
  const locked = pending || !online || !status || state.change !== change;
  const confirmation = useConfirmation(change, locked);
  const ready =
    status?.enabled &&
    ((status.has_token && !status.expired) ||
      Object.values(status.tokens ?? {}).some((item) => item.active)) &&
    !status.listen_error;
  return {
    state: status,
    confirmation,
    error,
    setError,
    issuedName: issued?.name,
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
