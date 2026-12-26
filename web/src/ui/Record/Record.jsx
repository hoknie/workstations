import React from "react";
import { ChevronRight } from "lucide-react";

import "./Record.css";

export function Record({
  icon: Icon,
  title,
  meta,
  children,
  onClick,
  href,
  navigate,
}) {
  const Tag = href ? "a" : onClick ? "button" : "div";
  function follow(event) {
    if (
      !navigate ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    event.preventDefault();
    navigate(href);
  }
  return (
    <Tag className="record" href={href} onClick={href ? follow : onClick}>
      <span className="recordIcon" aria-hidden="true">
        {Icon ? <Icon /> : Array.from(String(title))[0]?.toUpperCase()}
      </span>
      <span className="recordText">
        <strong>{title}</strong>
        {meta && <small>{meta}</small>}
      </span>
      {children}
      {(href || onClick) && <ChevronRight aria-hidden="true" />}
    </Tag>
  );
}
