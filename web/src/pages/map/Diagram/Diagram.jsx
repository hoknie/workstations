import React, { useEffect, useMemo, useRef, useState } from "react";
import { Background, MarkerType, ReactFlow } from "@xyflow/react";
import {
  Box,
  Globe,
  Layers,
  Maximize,
  Minus,
  Plus,
  Workflow,
} from "lucide-react";

import { MapInspector } from "#pages/map/MapInspector";
import { ResourceNode } from "#pages/map/ResourceNode";

import { ProfileSelector } from "#features/resources/ProfileSelector";

import { SearchPicker } from "#ui/SearchPicker";
import { Select } from "#ui/Select";

import { t } from "#i18n";

import { buildDiagram } from "#model/diagram";

import "@xyflow/react/dist/style.css";
import "./Diagram.css";

const fit = { padding: "4%", maxZoom: 1.1 };
const nodeTypes = { resource: ResourceNode };

export function Diagram({ storageKey, workspace, inspect }) {
  const { data } = workspace;
  const [scope, setScope] = useState(() => {
    try {
      const saved = sessionStorage.getItem(storageKey);
      return data.scopes?.some((s) => s.id === saved) ? saved : "";
    } catch {
      return "";
    }
  });
  const rows = data.services.filter((row) => !scope || row.scope === scope);

  const flow = useRef(null);
  const canvas = useRef(null);
  const autoFit = useRef(true);
  const [focus, setFocus] = useState("");
  const [hover, setHover] = useState(null);
  const topology = JSON.stringify(
    rows.map((r) => [r.name, r.dependencies ?? [], r.links ?? [], r.kind]),
  );
  const diagram = useMemo(() => buildDiagram(topology), [topology]);
  useEffect(() => {
    if (!diagram.nodes.some((n) => n.name === focus)) setFocus("");
    setHover(null);
  }, [diagram, focus]);
  const [picked, setPicked] = useState("");
  const inspector = useRef(null);
  useEffect(() => {
    inspector.current?.focus({ preventScroll: true });
    inspector.current?.scrollIntoView({ block: "nearest" });
  }, [picked]);
  const selected = rows.find((r) => r.name === picked);
  const anchor = diagram.nodes.find(
    (n) => n.name === (selected?.name || hover || focus),
  );
  const highlighted = new Set([anchor?.id]);
  const edges = diagram.edges.map((edge) => {
    const connected = anchor && [edge.source, edge.target].includes(anchor.id);
    if (connected) {
      highlighted.add(edge.source);
      highlighted.add(edge.target);
    }
    const incoming = connected && edge.target === anchor.id;
    const color = !connected
      ? "var(--map-edge)"
      : incoming
        ? "var(--infra)"
        : "var(--accent)";
    return {
      ...edge,
      className: connected ? (incoming ? "mapIncoming" : "mapOutgoing") : "",
      ariaLabel: t(
        edge.soft
          ? "{source} linked to {target}"
          : "{source} depends on {target}",
        {
          source:
            rows[Number(edge.source)].title || rows[Number(edge.source)].name,
          target:
            rows[Number(edge.target)].title || rows[Number(edge.target)].name,
        },
      ),
      style: {
        stroke: color,
        strokeDasharray: edge.soft ? "7 5" : undefined,
        strokeWidth: connected ? 2.3 : 1.8,
        opacity: !anchor || connected ? 1 : 0.18,
      },
      markerEnd: edge.soft
        ? undefined
        : {
            type: MarkerType.ArrowClosed,
            color,
            markerUnits: "userSpaceOnUse",
            width: 9,
            height: 9,
          },
    };
  });
  const nodes = diagram.nodes.map(
    ({ name, incoming, outgoing, ...node }, index) => ({
      ...node,
      className:
        anchor?.id === node.id
          ? "mapActive"
          : anchor && !highlighted.has(node.id)
            ? "mapMuted"
            : "",
      data: { row: rows[index], inspect: setPicked, incoming, outgoing },
    }),
  );

  useEffect(() => {
    autoFit.current = true;
    let previous;
    const observer = new ResizeObserver(([entry]) => {
      const next = entry.contentRect;
      const last = previous;
      previous = next;
      const api = flow.current;
      if (!last || !api || !next.width || !next.height) return;
      if (autoFit.current) {
        api.fitView(fit);
      } else {
        // Keep the same point under the center after a manual pan or zoom.
        const { x, y, zoom } = api.getViewport();
        api.setViewport({
          x: x + (next.width - last.width) / 2,
          y: y + (next.height - last.height) / 2,
          zoom,
        });
      }
    });
    observer.observe(canvas.current);
    return () => observer.disconnect();
  }, [topology]);

  function zoom(direction) {
    autoFit.current = false;
    if (direction > 0) flow.current?.zoomIn();
    else flow.current?.zoomOut();
  }

  function center(name) {
    setPicked("");
    autoFit.current = !name;
    setFocus(name);
    const node = diagram.nodes.find((n) => n.name === name);
    if (node) {
      flow.current?.setCenter(
        node.position.x + node.width / 2,
        node.position.y + node.height / 2,
        {
          zoom: 1.1,
          duration: 240,
        },
      );
    } else {
      flow.current?.fitView({ ...fit, duration: 240 });
    }
  }

  return (
    <section className="resourceMap">
      <h1>{t("Dependency map")}</h1>
      <p>
        {t("Resources")} - {nodes.length} - {t("Links")} - {edges.length}
      </p>
      <div className="mapFilters">
        <div className="mapProfile">
          {t("Profile")}
          <ProfileSelector workspace={workspace} />
        </div>
        <div className="mapEnvironment">
          {t("Environment")}
          <SearchPicker
            icon={Globe}
            label={t("Environment")}
            searchLabel={t("Search by environment name or ID")}
            value={scope}
            items={[
              { id: "", name: t("All environments") },
              ...(data.scopes ?? []).map(({ id, name }) => ({
                id,
                name,
                count: data.services.filter((row) => row.scope === id).length,
              })),
            ]}
            formatValue={({ id, name, count }) =>
              id ? (name || id) + " (" + count + ")" : name
            }
            renderMeta={({ count }) =>
              count != null && <small>({count})</small>
            }
            onSelect={(next) => {
              setScope(next);
              setPicked("");
              try {
                if (next) sessionStorage.setItem(storageKey, next);
                else sessionStorage.removeItem(storageKey);
              } catch {
                // Keep filtering even when tab storage is unavailable.
              }
              setFocus("");
              setHover(null);
            }}
          />
        </div>
      </div>
      <div className="mapToolbar">
        <Select
          icon={Workflow}
          aria-label={t("Resource on map")}
          value={rows.some((r) => r.name === focus) ? focus : ""}
          onChange={(event) => center(event.target.value)}
        >
          <option value="">{t("All resources")}</option>
          {rows.map((row) => (
            <option key={row.name} value={row.name}>
              {row.title || row.name}
            </option>
          ))}
        </Select>
        <button className="icon" title={t("Zoom out")} onClick={() => zoom(-1)}>
          <Minus />
        </button>
        <button className="icon" title={t("Zoom in")} onClick={() => zoom(1)}>
          <Plus />
        </button>
        <button
          className="icon"
          title={t("Fit map")}
          onClick={() => center("")}
        >
          <Maximize />
        </button>
      </div>
      <div
        className="mapStage"
        onKeyDown={(e) => {
          if (e.key === "Escape") setPicked("");
        }}
      >
        <div
          ref={canvas}
          className="mapCanvas"
          style={{ minHeight: Math.min(940, Math.ceil(diagram.height * 0.86)) }}
        >
          <ReactFlow
            key={topology}
            onPaneClick={() => setPicked("")}
            aria-label={t("Dependency map")}
            ariaLabelConfig={{
              "node.a11yDescription.default": t("Open resource details"),
              "node.a11yDescription.keyboardDisabled": t(
                "Open resource details",
              ),
              "edge.a11yDescription.default": t("Resource -> dependency"),
              "handle.ariaLabel": t("Dependency connection"),
            }}
            onMoveStart={(event) => {
              if (event) autoFit.current = false;
            }}
            onInit={(api) => {
              flow.current = api;
            }}
            nodes={nodes}
            edges={edges}
            nodeTypes={nodeTypes}
            fitView
            fitViewOptions={fit}
            minZoom={0.05}
            maxZoom={2}
            nodesDraggable={false}
            nodesConnectable={false}
            nodesFocusable={false}
            edgesFocusable={false}
            elementsSelectable={false}
            onNodeMouseEnter={(_, node) => setHover(node.data.row.name)}
            onNodeMouseLeave={() => setHover(null)}
          >
            <Background gap={22} color="var(--map-grid)" />
          </ReactFlow>
          {!rows.length && <p>{t("No resources to display")}</p>}
        </div>
        {selected && (
          <MapInspector
            inspector={inspector}
            selected={selected}
            workspace={workspace}
            edges={edges}
            anchor={anchor}
            inspect={inspect}
            close={() => setPicked("")}
          />
        )}
      </div>
      <div className="mapLegend">
        <span>
          <Box /> {t("Services")}
        </span>
        <span>
          <Layers /> {t("Infrastructure")}
        </span>
        <span>{t("Resource -> dependency")}</span>
        {edges.some((e) => e.soft) && (
          <span>
            <span className="softSample" />
            {t("Links")}
          </span>
        )}
      </div>
    </section>
  );
}
