import React, { useState } from "react";
import { Network } from "lucide-react";

import { RelatedResource } from "#features/resources/RelatedResource";

import { ActionMenu } from "#ui/ActionMenu";

import { t } from "#i18n";

import "./Dependencies.css";

export function Dependencies({ row, all, inspect }) {
  const names = [...new Set([...row.dependencies, ...(row.links || [])])];
  const [menu, setMenu] = useState(null);
  const close = () => setMenu(null);
  const label =
    t(row.links?.length ? "common.links" : "common.dependencies") +
    " - " +
    names.length;
  function open(event) {
    setMenu({ anchor: event.currentTarget, preview: false });
  }
  function follow(name) {
    close();
    inspect(name);
  }
  return (
    <>
      <button
        type="button"
        className="deps"
        aria-haspopup="dialog"
        aria-expanded={!!menu}
        onMouseEnter={(event) => {
          if (!menu) setMenu({ anchor: event.currentTarget, preview: true });
        }}
        onClick={open}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            open(event);
          }
        }}
      >
        <Network />
        {t("common.links")} - {names.length}
      </button>
      {menu && (
        <ActionMenu
          {...menu}
          label={label}
          className="dependencyTip"
          close={close}
        >
          <h3>
            <Network />
            {label}
          </h3>
          {names.map((name) => {
            const dep = all.find((r) => r.name === name);
            return dep ? (
              <RelatedResource key={name} resource={dep} inspect={follow}>
                {row.links?.includes(name) && " ⋯ " + t("common.links")}
              </RelatedResource>
            ) : (
              <small key={name}>{name}</small>
            );
          })}
        </ActionMenu>
      )}
    </>
  );
}
