import React from "react";
import {
  Clipboard,
  ExternalLink,
  FolderOpen,
  Link2,
  PenLine,
  RefreshCw,
  Star,
  Trash2,
} from "lucide-react";

import { ActionMenu } from "#ui/ActionMenu";

import { copyText } from "#hooks/useClipboard";
import { useDrawerRequest } from "#hooks/useDrawerRequest";

import { t } from "#i18n";

import { pathFor } from "#model/portal";
import { ConnectionKind, DrawerKind } from "#model/portalTypes";

export function WorkspaceOptions({ drawer, ctx, close }) {
  const { entry } = drawer;
  const { me, prefs, refresh, show } = ctx;
  const { message, send, busy } = useDrawerRequest({ close });
  const path = pathFor(entry.id);
  return (
    <ActionMenu anchor={drawer.anchor} label={entry.name} close={close}>
      <button
        onClick={() => {
          close();
          ctx.open(entry.id);
        }}
      >
        <FolderOpen />
        {t("portal.open")}
      </button>
      <button
        onClick={() => {
          // A same-origin child inherits the tab session without putting credentials in a URL.
          const child = window.open(path);
          if (child) child.opener = null;
          else ctx.open(entry.id);
          close();
        }}
      >
        <ExternalLink />
        {t("portal.openInNewTab")}
      </button>
      <button
        onClick={() => {
          ctx.favorite(entry.id);
          close();
        }}
      >
        <Star />
        {prefs.favorites?.includes(entry.id)
          ? t("portal.removeFromFavorites")
          : t("portal.addToFavorites")}
      </button>
      <button
        onClick={() => {
          refresh();
          close();
        }}
      >
        <RefreshCw />
        {t("common.refresh")}
      </button>
      <button
        disabled={busy}
        onClick={() =>
          send(
            () => copyText(location.origin + path),
            () => {
              ctx.status(t("common.copied"));
              close();
            },
          )
        }
      >
        <Clipboard />
        {t("portal.copyLink")}
      </button>
      {me.admin && !entry.organization_id && (
        <>
          {" "}
          <hr />
          {!me.team && (entry.kind === ConnectionKind.Local || entry.agent) && (
            <button onClick={() => show({ type: DrawerKind.Agent, entry })}>
              <Link2 />
              {entry.agent
                ? t("portal.teamConnection")
                : t("portal.connectTeam")}
            </button>
          )}
          <button onClick={() => show({ type: DrawerKind.Edit, entry })}>
            <PenLine />
            {t("common.edit")}
          </button>
          <button
            className="danger"
            onClick={() => show({ type: DrawerKind.Remove, entry })}
          >
            <Trash2 />
            {t("portal.removeFromPortal")}
          </button>
        </>
      )}
      {message && <p role="alert">{message}</p>}
    </ActionMenu>
  );
}
