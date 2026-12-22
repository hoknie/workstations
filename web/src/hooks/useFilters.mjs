import { useState } from "react";

export function useFilters() {
  const [query, setQuery] = useState(""),
    [filter, setFilter] = useState("All"),
    [group, setGroup] = useState("");
  const [scope, setScope] = useState(""),
    [tag, setTag] = useState(""),
    [menu, setMenu] = useState(false);
  const [tags, setTags] = useState([]);
  const [checked, setChecked] = useState([]);
  function reset(kind = "", state = "All") {
    setScope("");
    setTags([]);
    setTag("");
    setMenu(false);
    setGroup(kind);
    setFilter(state);
    setQuery("");
    setChecked([]);
  }
  function toggle(rows, on) {
    const names = rows.map((s) => s.name);
    setChecked((old) =>
      on
        ? [...new Set([...old, ...names])]
        : old.filter((n) => !names.includes(n)),
    );
  }
  const go = (kind = "", id = "") => {
    reset(kind);
    setTag(id);
  };
  function toggleTag(id) {
    setTag("");
    setTags((old) =>
      old.includes(id) ? old.filter((t) => t !== id) : [...old, id],
    );
    setChecked([]);
  }

  return {
    query,
    setQuery,
    filter,
    setFilter,
    group,
    scope,
    setScope,
    tag,
    tags,
    setTags,
    menu,
    setMenu,
    checked,
    setChecked,
    reset,
    toggle,
    go,
    toggleTag,
  };
}
