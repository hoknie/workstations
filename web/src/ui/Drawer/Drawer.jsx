import React, { useLayoutEffect, useRef } from "react";
import { X } from "lucide-react";

import { t } from "#i18n";

import "./Drawer.css";

export function Drawer({ title, close, children, wide, centered, fill }) {
  const dialog = useRef(null);
  const backdrop = useRef(false);
  function outside(event) {
    if (event.target !== event.currentTarget) return false;
    const { left, right, top, bottom } =
      event.currentTarget.getBoundingClientRect();
    return (
      event.clientX < left ||
      event.clientX >= right ||
      event.clientY < top ||
      event.clientY >= bottom
    );
  }
  useLayoutEffect(() => {
    const el = dialog.current;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className={[centered && "centered", wide && "wide", fill && "fill"]
        .filter(Boolean)
        .join(" ")}
      aria-label={title}
      onCancel={(event) => {
        if (event.target !== event.currentTarget) return;
        event.preventDefault();
        close();
      }}
      onPointerDown={(event) => {
        backdrop.current = outside(event);
      }}
      onClick={(event) => {
        if (backdrop.current && outside(event)) close();
        backdrop.current = false;
      }}
    >
      <aside>
        <div className="drawerTitle">
          <h2>{title}</h2>
          <button
            autoFocus
            className="icon"
            aria-label={t("common.close")}
            onClick={close}
          >
            <X />
          </button>
        </div>
        {children}
      </aside>
    </dialog>
  );
}
