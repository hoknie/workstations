import { useEffect, useLayoutEffect, useReducer, useRef } from "react";

import { FilterEvent, ResourceFilter } from "#model/resources";
import { filters } from "#model/status";
import { filterChoices, groups } from "#model/workspace";

const initial = {
  query: "",
  filter: ResourceFilter.All,
  group: "",
  tag: "",
  tags: [],
  picks: [],
  scope: "",
  menu: false,
  checked: [],
};

export function filterKey({ workspace, profile, preview, portalScope }) {
  if (portalScope)
    return "ws.filters." + JSON.stringify([portalScope, profile]);
  return "ws.filters." + JSON.stringify([workspace, profile, !!preview]);
}

export function restoreFilters(key, data, storage) {
  try {
    return validateFilters(
      JSON.parse((storage ?? sessionStorage).getItem(key)),
      data,
    );
  } catch {
    return initial;
  }
}

function validateFilters(saved, data) {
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
      result.tags = tags.filter((id) => rows.some((s) => s.tags.includes(id)));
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
}

const parameters = {
  query: "q",
  filter: "status",
  group: "kind",
  tag: "tag",
  scope: "scope",
  tags: "tags",
  picks: "pick",
};

export function readFilterParams(params, data) {
  const saved = {};
  for (const [field, name] of Object.entries(parameters)) {
    if (params.has(name))
      saved[field] = Array.isArray(initial[field])
        ? params.getAll(name)
        : params.get(name);
  }
  return Object.keys(saved).length ? validateFilters(saved, data) : null;
}

export function writeFilterParams(params, state) {
  for (const [field, name] of Object.entries(parameters)) {
    params.delete(name);
    const value = state[field];
    if (Array.isArray(value)) {
      for (const item of value) params.append(name, item);
    } else if (value && value !== initial[field]) params.set(name, value);
  }
}

export function saveFilters(
  { key, query, filter, group, tag, tags, scope, picks = [] },
  storage,
) {
  if (!key) return;
  try {
    if (
      !query &&
      filter === ResourceFilter.All &&
      !group &&
      !scope &&
      !picks.length
    )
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
    case FilterEvent.Restore:
      return { ...action.saved, key: action.key };
    case FilterEvent.ResetShared:
      return {
        ...initial,
        key: state.key,
        query: state.query,
        filter: state.filter,
      };
    case FilterEvent.Reset:
      return { ...initial, key: state?.key };
    case FilterEvent.Pick: {
      const key = action.value;
      const picks = state.picks.includes(key)
        ? state.picks.filter((k) => k !== key)
        : [...state.picks, key];
      if (key.startsWith("group:")) return { ...next, menu: state.menu, picks };
      return { ...next, menu: state.menu, group: "", tag: "", tags: [], picks };
    }
    case FilterEvent.Category:
      return {
        ...next,
        group: action.group,
        picks: state.picks.filter((key) => key.startsWith("group:")),
        tag: action.tag,
        tags: action.tags,
      };
    case FilterEvent.Scope:
    case FilterEvent.Filter:
    case FilterEvent.Query:
      return { ...next, [action.type]: action.value };
    case FilterEvent.Menu:
    case FilterEvent.Checked:
      return { ...state, [action.type]: action.value };
    case FilterEvent.Toggle: {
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
  const snapshot = useRef();
  useLayoutEffect(() => {
    if (!state.key) return;
    saveFilters(state);
    const url = new URL(location.href);
    writeFilterParams(url.searchParams, state);
    if (url.href !== location.href)
      history.replaceState(history.state, "", url);
  }, [state]);
  useEffect(() => {
    function onBack() {
      if (!snapshot.current || snapshot.current.portalScope) return;
      const saved = readFilterParams(
        new URLSearchParams(location.search),
        snapshot.current,
      );
      dispatch({
        type: FilterEvent.Restore,
        key: currentKey.current,
        saved: saved ?? initial,
      });
    }
    window.addEventListener("popstate", onBack);
    return () => window.removeEventListener("popstate", onBack);
  }, []);
  const setter = (type) => (value) => dispatch({ type, value });
  return {
    ...state,
    pick: setter(FilterEvent.Pick),
    setMenu: setter(FilterEvent.Menu),
    setChecked: setter(FilterEvent.Checked),
    toggle: (rows, on) =>
      dispatch({
        type: FilterEvent.Toggle,
        names: rows.map((s) => s.name),
        on,
      }),
    restore: (data) => {
      const key = filterKey(data);
      snapshot.current = data;
      if (currentKey.current === key) return;
      const fromUrl =
        !currentKey.current &&
        readFilterParams(new URLSearchParams(location.search), data);
      currentKey.current = key;
      dispatch({
        type: FilterEvent.Restore,
        key,
        saved: fromUrl || restoreFilters(key, data),
      });
    },
    reset: () => dispatch({ type: FilterEvent.Reset }),
    resetShared: () => dispatch({ type: FilterEvent.ResetShared }),
    setQuery: setter(FilterEvent.Query),
    setFilter: setter(FilterEvent.Filter),
    setScope: setter(FilterEvent.Scope),
    setCategory: (group = "", tag = "", tags = []) =>
      dispatch({ type: FilterEvent.Category, group, tag, tags }),
  };
}
