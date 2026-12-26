import React, { useLayoutEffect, useRef } from "react";
import { Terminal } from "lucide-react";

import { t } from "#i18n";

import "./LogView.css";

export function LogView({ rows, total, query, level, pages = 0, loadEarlier }) {
  const viewport = useRef(null);
  const anchor = useRef(null);
  const follow = useRef(true);
  const size = useRef(null);
  useLayoutEffect(() => {
    anchor.current = null;
    follow.current = !query && !level;
    viewport.current.scrollTop = 0;
  }, [query, level]);
  useLayoutEffect(() => {
    const el = viewport.current;
    if (anchor.current && pages > anchor.current.pages) {
      el.scrollTop += el.scrollHeight - anchor.current.height;
      anchor.current = null;
    } else if (follow.current) el.scrollTop = el.scrollHeight;
  }, [rows, query, level, pages]);
  useLayoutEffect(() => {
    const el = viewport.current;
    const observer = new ResizeObserver(() => {
      size.current = { width: el.clientWidth, height: el.clientHeight };
      if (follow.current) el.scrollTop = el.scrollHeight;
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return (
    <div className="logView">
      <div className="logHeader">
        <Terminal /> {t("logs.output")}{" "}
        <span>
          {t("logs.showingCountOfTotalLines", { count: rows.length, total })}
        </span>
      </div>
      <div
        className="logBody"
        ref={viewport}
        onScroll={({ currentTarget: el }) => {
          // Layout can dispatch scroll before ResizeObserver restores the tail.
          const previous = size.current;
          if (
            follow.current &&
            previous &&
            (previous.width !== el.clientWidth ||
              previous.height !== el.clientHeight)
          )
            return;
          follow.current =
            el.scrollHeight - el.scrollTop - el.clientHeight < 16;
          if (el.scrollTop <= 1 && !follow.current && loadEarlier) {
            anchor.current = { height: el.scrollHeight, pages };
            loadEarlier();
          }
        }}
        tabIndex={0}
        role="region"
        aria-label={t("logs.logLines")}
      >
        {!rows.length && (
          <div className="logEmpty">
            {total ? t("common.noMatches") : t("logs.logIsEmpty")}
          </div>
        )}
        {rows.map(({ number, source, time, level, message, details }) => (
          <div key={number} className="logRow">
            <span className="lineNumber" aria-hidden="true">
              {number}
            </span>
            <div>
              <div className="logMeta">
                {time ? <time>{time}</time> : <span>--:--:--</span>}
                {source && <span>{source}</span>}
                {level && <b data-level={level}>{t(level)}</b>}
              </div>
              <div className="logMessage">{message}</div>
              {details && (
                <details open={!!query}>
                  <summary>{t("logs.eventFields")}</summary>
                  <div className="logMessage">{details}</div>
                </details>
              )}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
