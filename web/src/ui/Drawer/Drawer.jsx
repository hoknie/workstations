import React, { useEffect, useRef } from "react";
import { X } from "lucide-react";

import { LanguageSelector } from "#ui/LanguageSelector";
import { ThemeSelector } from "#ui/ThemeSelector";

import { t } from "#i18n";

import "./Drawer.css";

export function Drawer({ title, close, children, wide }) {
  const dialog = useRef(null);
  useEffect(() => {
    const el = dialog.current;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className={wide ? "wide" : undefined}
      aria-label={title}
      onCancel={close}
      onClick={(e) => {
        if (e.target === dialog.current) close();
      }}
    >
      <aside>
        <div className="drawerTitle">
          <h2>{title}</h2>
          <LanguageSelector />
          <ThemeSelector />
          <button
            autoFocus
            className="icon"
            aria-label={t("Close")}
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
