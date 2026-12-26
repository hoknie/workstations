import React, { useEffect, useId, useRef } from "react";
import { Filter } from "lucide-react";

import "./FilterPanel.css";

export function FilterPanel({ open, onChange, label, children }) {
  const trigger = useRef(null);
  const panel = useRef(null);
  const id = useId();
  useEffect(() => {
    if (!open) return;
    function outside(event) {
      if (
        !panel.current?.contains(event.target) &&
        !trigger.current?.contains(event.target)
      )
        onChange(false);
    }
    function escape(event) {
      if (
        event.key === "Escape" &&
        !event.defaultPrevented &&
        trigger.current?.offsetWidth
      ) {
        onChange(false);
        trigger.current.focus();
      }
    }
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [open, onChange]);
  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="mobile"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => onChange(!open)}
      >
        <Filter />
        {label}
      </button>
      <div ref={panel} id={id} className={open ? "navbody open" : "navbody"}>
        {children}
      </div>
    </>
  );
}
