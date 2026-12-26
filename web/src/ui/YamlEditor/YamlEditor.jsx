import React, { useMemo, useRef } from "react";
import { visit } from "yaml";

import "./YamlEditor.css";

function highlight(doc, value) {
  const parts = [];
  let cursor = 0;
  visit(doc, {
    Scalar(key, node) {
      if (!node.range) return;
      const [start, end] = node.range;
      if (start < cursor) return;
      const kind =
        key === "key"
          ? "key"
          : typeof node.value === "string"
            ? "string"
            : "literal";
      parts.push(
        value.slice(cursor, start),
        <span key={start} className={kind}>
          {value.slice(start, end)}
        </span>,
      );
      cursor = end;
    },
  });
  return [...parts, value.slice(cursor), "\n"];
}
export function YamlEditor({ doc, value, ...props }) {
  const layer = useRef(null);
  const content = useMemo(() => highlight(doc, value), [doc, value]);
  return (
    <div className="yamlEditor">
      <pre aria-hidden="true" ref={layer}>
        {content}
      </pre>
      <textarea
        {...props}
        wrap="off"
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        value={value}
        onScroll={({ currentTarget }) => {
          layer.current.scrollTop = currentTarget.scrollTop;
          layer.current.scrollLeft = currentTarget.scrollLeft;
        }}
      />
    </div>
  );
}
