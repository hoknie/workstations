import React, { useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";

import "./ActionMenu.css";

export function ActionMenu({ anchor, label, close, children }) {
  const ref = useRef(null);
  const dismiss = useRef(close);
  dismiss.current = close;
  useLayoutEffect(() => {
    const menu = ref.current;
    function position() {
      if (!anchor.isConnected) return dismiss.current();
      const box = anchor.getBoundingClientRect();
      const top =
        box.bottom + 6 + menu.offsetHeight <= innerHeight
          ? box.bottom + 6
          : box.top - 6 - menu.offsetHeight;
      menu.style.left =
        Math.max(8, Math.min(innerWidth - 8, box.right) - menu.offsetWidth) +
        "px";
      menu.style.top = Math.max(8, top) + "px";
    }
    function outside(event) {
      if (!menu.contains(event.target)) dismiss.current();
    }
    function key(event) {
      if (event.key === "Escape") {
        event.preventDefault();
        dismiss.current();
        anchor.focus();
        return;
      }
      if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const items = Array.from(menu.querySelectorAll("button:enabled"));
      const index = items.indexOf(document.activeElement);
      items[
        event.key === "Home"
          ? 0
          : event.key === "End"
            ? items.length - 1
            : (index + (event.key === "ArrowDown" ? 1 : -1) + items.length) %
              items.length
      ]?.focus();
    }
    position();
    menu.querySelector("button")?.focus({ preventScroll: true });
    const observer = new ResizeObserver(position);
    observer.observe(menu);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    menu.addEventListener("keydown", key);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      menu.removeEventListener("keydown", key);
    };
  }, [anchor]);
  return createPortal(
    <div ref={ref} role="dialog" aria-label={label} className="actionMenu">
      {children}
    </div>,
    document.body,
  );
}
