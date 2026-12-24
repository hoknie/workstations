import React from "react";
import { X } from "lucide-react";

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
      aria-label={t("Details") + " - " + selected.name}
      className="mapInspector"
    >
      <div>
        <strong>{selected.title || selected.name}</strong>
        <ResourceBadge s={selected} />
        <button className="icon" aria-label={t("Close")} onClick={close}>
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
            {t("Links")} {links.length}
          </span>
        )}
        <span>
          {t("Dependencies")}{" "}
          {edges.filter((e) => !e.soft && e.source === anchor.id).length}
        </span>
        <span>
          {t("Used by")}{" "}
          {edges.filter((e) => !e.soft && e.target === anchor.id).length}
        </span>
      </div>
      {!data.preview && (
        <Actions
          s={selected}
          run={workspace.run}
          disabled={workspace.disabled}
          full
        />
      )}
      <button className="link" onClick={() => inspect(selected.name)}>
        {t("Open resource details")}
      </button>
    </section>
  );
}
