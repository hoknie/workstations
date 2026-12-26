import React from "react";
import { X } from "lucide-react";

import { t } from "#i18n";

import { ResourceFilter } from "#model/resources";
import { groups, tagInfo } from "#model/workspace";

import "#pages/resources/tags.css";

export function ActiveFilters({
  workspace,
  selection,
  selected,
  tagLabel,
  showReset = true,
}) {
  const { data, scopeName } = workspace;
  const {
    pick,
    group,
    scope,
    tags,
    query,
    filter,
    setCategory,
    setScope,
    reset,
  } = selection;
  if (
    !selected.length &&
    !group &&
    !scope &&
    filter === ResourceFilter.All &&
    !query
  )
    return null;
  return (
    <div className="activeTags">
      {selected.map((o) => (
        <button key={o.key} onClick={() => pick(o.key)}>
          {o.color && (
            <span className="tagDot" style={{ backgroundColor: o.color }} />
          )}
          {o.name || t(groups[o.kind])}
          <X />
        </button>
      ))}
      {group && (
        <button onClick={() => setCategory()}>
          {tags.length
            ? "#" + tagInfo(data, group, tags[0]).name
            : tagLabel || t(groups[group])}
          <X />
        </button>
      )}
      {scope && (
        <button onClick={() => setScope("")}>
          {scopeName(scope)}
          <X />
        </button>
      )}
      {showReset && (
        <button className="link" onClick={reset}>
          {t("resources.resetFilters")}
        </button>
      )}
    </div>
  );
}
