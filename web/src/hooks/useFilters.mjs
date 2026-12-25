import { useEffect, useReducer, useRef } from "react";

import { filters } from "#model/status";
import { filterChoices, groups } from "#model/workspace";

const initial = {
  query: "",
  filter: "All",
  group: "",
  tag: "",
  tags: [],
  picks: [],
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
    if (Array.isArray(saved.picks)) {
      const valid = new Set(
        filterChoices(data)
          .filter((o) => o.count > 0)
          .map((o) => o.key),
      );
      result.picks = saved.picks.filter((k) => valid.has(k));
    }
    return result;
  } catch {
    return initial;
  }
}

export function saveFilters(
  { key, query, filter, group, tag, tags, scope, picks = [] },
  storage,
) {
  if (!key) return;
  try {
    if (!query && filter === "All" && !group && !scope && !picks.length)
      (storage ?? sessionStorage).removeItem(key);
    else
      (storage ?? sessionStorage).setItem(
        key,
        JSON.stringify({ query, filter, group, tag, tags, scope, picks }),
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
    case "resetShared":
      return {
        ...initial,
        key: state.key,
        query: state.query,
        filter: state.filter,
      };
    case "reset":
      return { ...initial, key: state?.key };
    case "pick": {
      const key = action.value;
      const picks = state.picks.includes(key)
        ? state.picks.filter((k) => k !== key)
        : [...state.picks, key];
      if (key.startsWith("group:")) return { ...next, menu: state.menu, picks };
      return { ...next, menu: state.menu, group: "", tag: "", tags: [], picks };
    }
    case "category":
      return {
        ...next,
        group: action.group,
        picks: state.picks.filter((key) => key.startsWith("group:")),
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
    pick: setter("pick"),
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
    resetShared: () => dispatch({ type: "resetShared" }),
    setQuery: setter("query"),
    setFilter: setter("filter"),
    setScope: setter("scope"),
    setCategory: (group = "", tag = "", tags = []) =>
      dispatch({ type: "category", group, tag, tags }),
  };
}
