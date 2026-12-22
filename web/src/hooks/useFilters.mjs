import { useEffect, useReducer, useRef } from "react";

import { filters } from "#model/status";
import { groups } from "#model/workspace";

const initial = {
  query: "",
  filter: "All",
  group: "",
  tag: "",
  tags: [],
  scope: "",
  menu: false,
  checked: [],
};

export function filterKey({ workspace, profile, preview }) {
  return "ws.filters." + JSON.stringify([workspace, profile, !!preview]);
}

export function restoreFilters(key, data, storage) {
  try {
    const saved = JSON.parse((storage ?? sessionStorage).getItem(key));
    if (!saved) return initial;
    const { query, filter, group, tag, tags, scope } = saved;
    const result = { ...initial };
    if (typeof query === "string") result.query = query;
    if (typeof filter === "string" && Object.hasOwn(filters, filter))
      result.filter = filter;
    if (scope && data.scopes?.some((s) => s.id === scope)) result.scope = scope;
    if (typeof group === "string" && Object.hasOwn(groups, group)) {
      const rows = data.services.filter((s) => s.kind === group);
      if (rows.length) result.group = group;
      if (tag && rows.some((s) => s.tags.some((t) => t.split(":")[0] === tag)))
        result.tag = tag;
      if (Array.isArray(tags))
        result.tags = tags.filter((id) =>
          rows.some((s) => s.tags.includes(id)),
        );
    }
    return result;
  } catch {
    return initial;
  }
}

export function saveFilters(
  { key, query, filter, group, tag, tags, scope },
  storage,
) {
  if (!key) return;
  try {
    if (!query && filter === "All" && !group && !scope)
      (storage ?? sessionStorage).removeItem(key);
    else
      (storage ?? sessionStorage).setItem(
        key,
        JSON.stringify({ query, filter, group, tag, tags, scope }),
      );
  } catch {
    // Filters still work in memory when browser storage is unavailable.
  }
}

export function filterReducer(state, action) {
  const next = { ...state, menu: false, checked: [] };
  switch (action.type) {
    case "restore":
      return { ...action.saved, key: action.key };
    case "reset":
      return { ...initial, key: state?.key };
    case "category":
      return {
        ...next,
        group: action.group,
        tag: action.tag,
        tags: action.tags,
      };
    case "scope":
    case "filter":
    case "query":
      return { ...next, [action.type]: action.value };
    case "menu":
    case "checked":
      return { ...state, [action.type]: action.value };
    case "toggle": {
      const { names, on } = action;
      const checked = on
        ? [...new Set([...state.checked, ...names])]
        : state.checked.filter((n) => !names.includes(n));
      return { ...state, checked };
    }
    default:
      return state;
  }
}

export function useFilters() {
  const [state, dispatch] = useReducer(filterReducer, initial);
  const currentKey = useRef();
  useEffect(() => saveFilters(state), [state]);
  const setter = (type) => (value) => dispatch({ type, value });
  return {
    ...state,
    setMenu: setter("menu"),
    setChecked: setter("checked"),
    toggle: (rows, on) =>
      dispatch({ type: "toggle", names: rows.map((s) => s.name), on }),
    restore: (data) => {
      const key = filterKey(data);
      if (currentKey.current === key) return;
      currentKey.current = key;
      dispatch({ type: "restore", key, saved: restoreFilters(key, data) });
    },
    reset: () => dispatch({ type: "reset" }),
    setQuery: setter("query"),
    setFilter: setter("filter"),
    setScope: setter("scope"),
    setCategory: (group = "", tag = "", tags = []) =>
      dispatch({ type: "category", group, tag, tags }),
  };
}
