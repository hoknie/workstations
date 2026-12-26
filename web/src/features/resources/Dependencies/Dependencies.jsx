import React, { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Network } from "lucide-react";

import { ResourceBadge } from "#features/resources/ResourceBadge";

import { t } from "#i18n";

import "./Dependencies.css";

export function Dependencies({ row, all, inspect }) {
  const names = [...row.dependencies, ...(row.links || [])];
  const anchor = useRef(null);
  const id = useId();
  const [position, setPosition] = useState(null);
  function show() {
    const box = anchor.current.getBoundingClientRect();
    const above = box.top > innerHeight / 2;
    setPosition({
      "--anchor-left": `${box.left}px`,
      [above ? "bottom" : "top"]:
        `calc(${above ? innerHeight - box.top : box.bottom}px + var(--space-8))`,
    });
  }
  function hide() {
    setPosition(null);
  }
  const open = !!position;
  useEffect(() => {
    if (!open) return;
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, [open]);
  return (
    <>
      <button
        className="deps"
        ref={anchor}
        aria-describedby={open ? id : undefined}
        onMouseEnter={show}
        onFocus={show}
        onMouseLeave={hide}
        onBlur={hide}
        onKeyDown={(e) => {
          if (e.key === "Escape") hide();
        }}
        onClick={() => inspect(row.name)}
      >
        <Network />
        {t("common.links")} - {names.length}
      </button>
      {open &&
        createPortal(
          <div
            role="tooltip"
            className="dependencyTip"
            style={position}
            id={id}
          >
            <h3>
              <Network />
              {t(
                row.links?.length ? "common.links" : "common.dependencies",
              )} - {names.length}
            </h3>
            {names.slice(0, 5).map((name) => {
              const dep = all.find((r) => r.name === name);
              return (
                <div key={name}>
                  <strong>
                    {dep?.title || name}
                    {row.links?.includes(name) && " ⋯ " + t("common.links")}
                  </strong>
                  {dep && <ResourceBadge s={dep} />}
                </div>
              );
            })}
            {names.length > 5 && (
              <small>
                {t("resources.seeCountMoreInResourceDetails", {
                  count: names.length - 5,
                })}
              </small>
            )}
          </div>,
          document.body,
        )}
    </>
  );
}
