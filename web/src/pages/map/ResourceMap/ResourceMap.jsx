import React, { useEffect, useMemo, useRef, useState } from "react";
import { Graph, layout } from "@dagrejs/dagre";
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

import { ResourceNode } from "#pages/map/ResourceNode";

import { ProfileSelector } from "#features/resources/ProfileSelector";

import { Select } from "#ui/Select";

import { t } from "#i18n";

import "@xyflow/react/dist/style.css";
import "./ResourceMap.css";

const width = 188;
const height = 78;
const fit = { padding: "4%", maxZoom: 1.1 };

// Only a change in topology should undo a user's pan or zoom.
function buildDiagram(topology) {
  const graph = new Graph();
  graph.setGraph({
    rankdir: "LR",
    ranksep: 84,
    nodesep: 24,
    marginx: 6,
    marginy: 6,
  });
  graph.setDefaultEdgeLabel(() => ({}));
  const entries = JSON.parse(topology);
  const ids = new Map(entries.map(([name], i) => [name, String(i)]));
  for (const id of ids.values()) graph.setNode(id, { width, height });
  for (const [name, dependencies] of entries) {
    for (const dep of dependencies) {
      if (ids.has(dep)) graph.setEdge(ids.get(name), ids.get(dep));
    }
  }
  layout(graph);
  return {
    nodes: entries.map(([name]) => {
      const id = ids.get(name);
      const { x, y } = graph.node(id);
      return {
        id,
        name,
        type: "resource",
        position: { x: x - width / 2, y: y - height / 2 },
        width,
        height,
        // Fixed-size cards keep their measured handle positions across status updates.
        measured: { width, height },
        incoming: graph.inEdges(id).length > 0,
        outgoing: graph.outEdges(id).length > 0,
      };
    }),
    edges: graph.edges().map(({ v, w }) => ({
      id: v + "-" + w,
      source: v,
      target: w,
    })),
  };
}

const nodeTypes = { resource: ResourceNode };

export function ResourceMap({ workspace, inspect }) {
  const { data } = workspace;
  const key =
    "ws.map.scope." +
    JSON.stringify([data.workspace, data.profile, !!data.preview]);
  return (
    <Diagram
      key={key}
      storageKey={key}
      workspace={workspace}
      inspect={inspect}
    />
  );
}

function Diagram({ storageKey, workspace, inspect }) {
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
    rows.map((r) => [r.name, r.dependencies ?? []]),
  );
  const diagram = useMemo(() => buildDiagram(topology), [topology]);
  useEffect(() => {
    if (!diagram.nodes.some((n) => n.name === focus)) setFocus("");
    setHover(null);
  }, [diagram, focus]);
  const anchor = diagram.nodes.find((n) => n.name === (hover || focus));
  const highlighted = new Set([anchor?.id]);
  const edges = diagram.edges.map((edge) => {
    const connected = anchor && [edge.source, edge.target].includes(anchor.id);
    if (connected) {
      highlighted.add(edge.source);
      highlighted.add(edge.target);
    }
    const color = connected ? "var(--accent)" : "var(--map-edge)";
    return {
      ...edge,
      ariaLabel: t("{source} depends on {target}", {
        source: rows[Number(edge.source)].name,
        target: rows[Number(edge.target)].name,
      }),
      style: {
        stroke: color,
        strokeWidth: connected ? 2.8 : 1.8,
        opacity: !anchor || connected ? 1 : 0.18,
      },
      markerEnd: { type: MarkerType.ArrowClosed, color },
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
      data: { row: rows[index], inspect, incoming, outgoing },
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
    autoFit.current = !name;
    setFocus(name);
    const node = diagram.nodes.find((n) => n.name === name);
    if (node) {
      flow.current?.setCenter(
        node.position.x + width / 2,
        node.position.y + height / 2,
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
        <label>
          {t("Profile")}
          <ProfileSelector workspace={workspace} />
        </label>
        <label>
          {t("Environment")}
          <Select
            icon={Globe}
            aria-label={t("Environment")}
            value={scope}
            onChange={(e) => {
              const next = e.target.value;
              setScope(next);
              try {
                if (next) sessionStorage.setItem(storageKey, next);
                else sessionStorage.removeItem(storageKey);
              } catch {
                // Keep filtering even when tab storage is unavailable.
              }
              setFocus("");
              setHover(null);
            }}
          >
            <option value="">{t("All environments")}</option>
            {data.scopes?.map((s) => (
              <option value={s.id} key={s.id}>
                {s.name || s.id} (
                {data.services.filter((r) => r.scope === s.id).length})
              </option>
            ))}
          </Select>
        </label>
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
      <div ref={canvas} className="mapCanvas">
        <ReactFlow
          key={topology}
          aria-label={t("Dependency map")}
          ariaLabelConfig={{
            "node.a11yDescription.default": t("Open resource details"),
            "node.a11yDescription.keyboardDisabled": t("Open resource details"),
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
      <div className="mapLegend">
        <span>
          <Box /> {t("Services")}
        </span>
        <span>
          <Layers /> {t("Infrastructure")}
        </span>
        <span>{t("Resource -> dependency")}</span>
      </div>
    </section>
  );
}
