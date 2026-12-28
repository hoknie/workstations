import React from "react";

import { commandLines } from "#model/runtime";

import "./CommandText.css";

export function CommandText({ value }) {
  const lines = commandLines(value);
  if (lines.length === 1) return value;
  return (
    <span className="commandText">
      {lines.map((line, index) => (
        <React.Fragment key={index}>
          {index > 0 && " "}
          <span>{line}</span>
        </React.Fragment>
      ))}
    </span>
  );
}
