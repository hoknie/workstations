import React from "react";

import "./Toggle.css";

export function Toggle({ children, ...input }) {
  return (
    <label className="toggleField">
      <span>{children}</span>
      <input type="checkbox" {...input} />
    </label>
  );
}
