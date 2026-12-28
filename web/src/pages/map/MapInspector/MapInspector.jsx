import React from "react";
import { Info, X } from "lucide-react";

import { Actions } from "#features/resources/Actions";
import { ResourceBadge } from "#features/resources/ResourceBadge";

import { t } from "#i18n";

export function MapInspector({
  inspector,
  selected,
  workspace,
  edges,
  anchor,
  inspect,
  close,
}) {
  const { data } = workspace;
  const links = edges.filter(
    (e) => e.soft && [e.source, e.target].includes(anchor.id),
  );
  return (
    <section
      ref={inspector}
      tabIndex={-1}
      role="region"
      aria-label={t("common.details") + " - " + selected.name}
      className="mapInspector"
    >
      <div>
        <strong>{selected.title || selected.name}</strong>
        <ResourceBadge s={selected} />
        <button className="icon" aria-label={t("common.close")} onClick={close}>
          <X />
        </button>
      </div>
      <small>
        {selected.name} -{" "}
        {data.scopes?.find((s) => s.id === selected.scope)?.name ||
          selected.scope}{" "}
        {selected.ports?.length > 0 && " - " + selected.ports.join(", ")}
      </small>
      {selected.description && <p>{selected.description}</p>}
      <div className="mapDirections">
        {links.length > 0 && (
          <span>
            {t("common.links")} {links.length}
          </span>
        )}
        <span>
          {t("common.dependencies")}{" "}
          {edges.filter((e) => !e.soft && e.source === anchor.id).length}
        </span>
        <span>
          {t("common.usedBy")}{" "}
          {edges.filter((e) => !e.soft && e.target === anchor.id).length}
        </span>
      </div>
      <div className="mapActions">
        {!data.preview && <Actions s={selected} workspace={workspace} />}
        <button
          className="icon"
          title={t("map.openResourceDetails")}
          aria-label={t("map.openResourceDetails")}
          onClick={() => inspect(selected.name)}
        >
          <Info />
        </button>
      </div>
    </section>
  );
}
