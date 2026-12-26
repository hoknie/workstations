import React, { useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";

import "./ActionMenu.css";

export function ActionMenu({
  anchor,
  label,
  close,
  children,
  preview = false,
  className = "",
}) {
  const ref = useRef(null);
  const dismiss = useRef(close);
  dismiss.current = close;
  useLayoutEffect(() => {
    const menu = ref.current;
    let timer;
    function stay() {
      clearTimeout(timer);
    }
    function leave() {
      stay();
      timer = setTimeout(() => {
        if (!menu.contains(document.activeElement)) dismiss.current();
      }, 200);
    }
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
      if (!menu.contains(event.target) && !anchor.contains(event.target))
        dismiss.current();
    }
    function key(event) {
      if (event.key === "Escape") {
        event.preventDefault();
        dismiss.current();
        if (!preview) anchor.focus();
        return;
      }
      if (
        preview ||
        !["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)
      )
        return;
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
    if (preview) {
      anchor.addEventListener("mouseleave", leave);
      anchor.addEventListener("mouseenter", stay);
      menu.addEventListener("mouseenter", stay);
      menu.addEventListener("mouseleave", leave);
    } else {
      menu.querySelector("button:enabled")?.focus({ preventScroll: true });
    }
    const observer = new ResizeObserver(position);
    observer.observe(menu);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    const keys = preview ? document : menu;
    keys.addEventListener("keydown", key);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      keys.removeEventListener("keydown", key);
      stay();
      anchor.removeEventListener("mouseleave", leave);
      anchor.removeEventListener("mouseenter", stay);
      menu.removeEventListener("mouseenter", stay);
      menu.removeEventListener("mouseleave", leave);
    };
  }, [anchor, preview]);
  return createPortal(
    <div
      ref={ref}
      role="dialog"
      aria-label={label}
      className={("actionMenu " + className).trim()}
    >
      {children}
    </div>,
    document.body,
  );
}
