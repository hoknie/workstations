import React from "react";

import "./Badge.css";

export function Badge({ tone, title, children }) {
  return (
    <span className={"badge " + tone} title={title}>
      <i />
      {children}
    </span>
  );
}
