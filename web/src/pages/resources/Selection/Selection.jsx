import React from "react";

import { mutable } from "#model/workspace";

import "./Selection.css";

export function Selection({ rows, checked, toggle, title }) {
  rows = rows.filter(mutable);
  const count = rows.filter((s) => checked.includes(s.name)).length;
  return (
    <input
      className="selection"
      type="checkbox"
      aria-label={title}
      disabled={!rows.length}
      checked={!!rows.length && count === rows.length}
      ref={(el) => {
        if (el) el.indeterminate = count > 0 && count < rows.length;
      }}
      onChange={(e) => toggle(rows, e.target.checked)}
    />
  );
}
