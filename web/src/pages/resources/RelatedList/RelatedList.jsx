import React, { useLayoutEffect, useRef } from "react";

import "./RelatedList.css";

const limit = 5;

export function RelatedList({ children }) {
  const firstRows = useRef(null);
  const scrollable = Array.isArray(children) && children.length > limit;
  useLayoutEffect(() => {
    if (!scrollable) return;
    const rows = firstRows.current;
    const list = rows.parentElement;
    // A long name or a translated status can wrap onto a second line.
    const resize = () => {
      list.style.maxHeight = rows.getBoundingClientRect().height + "px";
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(rows);
    return () => observer.disconnect();
  }, [scrollable]);

  if (!scrollable) return children;
  return (
    <div className="relatedList">
      <div ref={firstRows}>{children.slice(0, limit)}</div>
      {children.slice(limit)}
    </div>
  );
}
