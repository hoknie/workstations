import React, { useState } from "react";

import { Drawer } from "#ui/Drawer";
import { SearchField } from "#ui/SearchField";

import { t } from "#i18n";

import { pathFor, searchable } from "#model/portal";
import { DrawerKind, PortalPage } from "#model/portalTypes";

export function CommandPalette({ ctx, close }) {
  const { entries, route, show, me, refresh } = ctx;
  const [query, search] = useState("");
  const term = query.toLowerCase().trim();
  const go = (path) => {
    close();
    route.go(path);
  };
  const resourceHits = entries
    .flatMap((e) =>
      e.services
        .filter((s) => [s.name, s.title].join(" ").toLowerCase().includes(term))
        .slice(0, 10)
        .map((s) => ({ entry: e, s })),
    )
    .slice(0, 25);
  return (
    <Drawer centered title={t("common.search")} close={close}>
      <SearchField
        autoFocus

        value={query}
        onChange={(e) => search(e.target.value)}
        placeholder={t("portal.searchWorkspacesAndResources")}
      />
      <h3>{t("common.workspaces")}</h3>
      {entries
        .filter((e) => searchable(e).includes(term))
        .slice(0, 20)
        .map((e) => (
          <button
            key={e.id}
            className="link"
            onClick={() => {
              close();
              ctx.open(e.id);
            }}
          >
            {e.name}
            <small>
              {e.organization || me.organization || t("common.personal")}
            </small>
          </button>
        ))}
      {term && resourceHits.length > 0 && (
        <>
          <h3>{t("common.resources")}</h3>
          {resourceHits.map(({ entry, s }) => (
            <button
              className="link"
              key={JSON.stringify([entry.id, s.name])}
              onClick={() =>
                go(pathFor(entry.id, PortalPage.Resources, s.name))
              }
            >
              {s.title || s.name}
              <small>{entry.name}</small>
            </button>
          ))}
        </>
      )}
      <h3>{t("common.actions")}</h3>
      {me.admin && (
        <button
          className="link"
          onClick={() => show({ type: DrawerKind.Edit })}
        >
          {t("portal.addWorkspace")}
        </button>
      )}
      <button
        className="link"
        onClick={() => {
          refresh();
          close();
        }}
      >
        {t("common.refresh")}
      </button>
    </Drawer>
  );
}
