import React, { useId, useLayoutEffect, useRef, useState } from "react";
import { Check, ChevronDown, Search } from "lucide-react";

import { t } from "#i18n";

import "./SearchPicker.css";

export function SearchPicker({
  items,
  value,
  onSelect,
  disabled = false,
  icon: Icon,
  label,
  searchLabel,
  className = "",
  triggerClass = "",
  placeholder,
  allowCustom = false,
  customLabel = t("common.useThisId"),
  formatValue = ({ name, id }) => name || id,
  renderMeta,
}) {
  const listId = useId();
  const trigger = useRef(null);
  const menu = useRef(null);
  const highlight = useRef(null);
  const [query, setQuery] = useState(null);
  const [index, setIndex] = useState(0);
  const open = !disabled && query !== null;
  const term = query?.trim().toLowerCase() || "";
  const matches = items.filter(({ name, id }) =>
    [name, id].some((text) => text?.toLowerCase().includes(term)),
  );
  const typed = query?.trim();
  if (
    allowCustom &&
    typed &&
    !items.some((item) => item.id === typed || item.name === typed)
  ) {
    matches.push({ id: typed, name: customLabel });
  }
  const current = items.find((item) => item.id === value);
  const cursor = Math.min(Math.max(0, index), matches.length - 1);

  useLayoutEffect(() => {
    if (!open) return;
    const anchor = trigger.current;
    const panel = menu.current;
    const dialog = anchor.closest("dialog");
    function place() {
      if (!dialog) return;
      const box = anchor.getBoundingClientRect();
      const viewport = window.visualViewport;
      const top = viewport?.offsetTop || 0;
      const bottom = top + (viewport?.height || innerHeight);
      const below = bottom - box.bottom - 14;
      const above = box.top - top - 14;
      const up = below < 320 && above > below;
      panel.style.width = box.width + "px";
      panel.style.left = box.left + "px";
      panel.style.maxHeight = Math.max(0, up ? above : below) + "px";
      panel.style.top = up ? "auto" : box.bottom + 6 + "px";
      panel.style.bottom = up ? innerHeight - box.top + 6 + "px" : "auto";
    }
    place();
    panel.querySelector("input").focus({ preventScroll: true });
    if (!dialog) return;
    const observer = new ResizeObserver(place);
    observer.observe(dialog);
    observer.observe(anchor);
    dialog.addEventListener("scroll", place);
    window.addEventListener("resize", place);
    window.visualViewport?.addEventListener("resize", place);
    return () => {
      observer.disconnect();
      dialog.removeEventListener("scroll", place);
      window.removeEventListener("resize", place);
      window.visualViewport?.removeEventListener("resize", place);
    };
  }, [open]);

  useLayoutEffect(() => {
    const row = highlight.current;
    if (!row) return;
    const list = row.parentElement;
    const bounds = list.getBoundingClientRect();
    const item = row.getBoundingClientRect();
    if (item.top < bounds.top) list.scrollTop += item.top - bounds.top;
    else if (item.bottom > bounds.bottom)
      list.scrollTop += item.bottom - bounds.bottom;
  }, [cursor, query]);

  function toggle() {
    setIndex(Math.max(0, items.indexOf(current)));
    setQuery(open ? null : "");
  }
  function close(item) {
    if (item) onSelect(item.id);
    setQuery(null);
    trigger.current.focus({ preventScroll: true });
  }
  function navigate(event) {
    if (event.nativeEvent.isComposing) return;
    switch (event.key) {
      case "Escape":
        close();
        break;
      case "Enter":
        if (matches[cursor]) close(matches[cursor]);
        break;
      case "ArrowDown":
        setIndex(Math.min(cursor + 1, matches.length - 1));
        break;
      case "ArrowUp":
        setIndex(Math.max(0, cursor - 1));
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }
  return (
    <div
      className={("searchPicker " + className).trim()}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setQuery(null);
      }}
    >
      <button
        type="button"
        ref={trigger}
        className={("pickerTrigger " + triggerClass).trim()}
        disabled={disabled}
        value={value}
        aria-label={
          placeholder ? label : label + " - " + (current?.name || value)
        }
        title={current?.id || value || undefined}
        aria-expanded={open}
        aria-haspopup="listbox"
        onMouseDown={(event) => event.preventDefault()}
        onClick={toggle}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" && !open) {
            event.preventDefault();
            toggle();
          }
        }}
      >
        {Icon && <Icon />}
        <span>{current ? formatValue(current) : value || placeholder}</span>
        <ChevronDown />
      </button>
      {open && (
        <div className="pickerMenu" ref={menu}>
          <label className="search">
            <Search />
            <input
              type="search"
              autoComplete="off"
              role="combobox"
              aria-autocomplete="list"
              aria-expanded="true"
              aria-label={searchLabel}
              placeholder={searchLabel}
              aria-controls={listId}
              aria-activedescendant={
                matches[cursor] ? listId + "-" + cursor : undefined
              }
              value={query}
              onChange={(event) => {
                setQuery(event.target.value);
                setIndex(0);
              }}
              onKeyDown={navigate}
            />
          </label>
          <div
            id={listId}
            role="listbox"
            aria-label={label}
            onMouseDown={(event) => event.preventDefault()}
          >
            {matches.map((item, i) => (
              <div
                key={item.id}
                id={listId + "-" + i}
                role="option"
                data-id={item.id}
                aria-selected={item.id === value}
                ref={i === cursor ? highlight : null}
                className={i === cursor ? "highlighted" : undefined}
                onClick={() => close(item)}
              >
                <strong>{item.name || item.id}</strong>
                {item.name && item.id && item.id !== item.name && (
                  <code>{item.id}</code>
                )}
                {renderMeta?.(item)}
                {item.id === value && <Check />}
              </div>
            ))}
          </div>
          {!matches.length && <div role="status">{t("common.noMatches")}</div>}
        </div>
      )}
    </div>
  );
}
