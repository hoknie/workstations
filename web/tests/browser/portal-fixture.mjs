import { resolve } from "node:path";
import { buildSync } from "esbuild";

// Use the real Portal and dashboard components with controlled HTTP timing.
// No process, credentials or current workspace is needed.
const root = resolve(import.meta.dirname, "../..");
const bundle = buildSync({
  stdin: {
    resolveDir: root,
    loader: "jsx",
    contents: `
 import React from "react";
 import {createRoot} from "react-dom/client";
 import {Portal} from "#portal/Portal";
 import {portalApi} from "#api/portal";
 import {ProfileSelector} from "#features/resources/ProfileSelector";
 const root=createRoot(document.getElementById("root"));
 const api=portalApi("");
 const me={admin:true,id:"local",name:"Local",intervals:{background:3600}};
 window.profile=profile=>root.render(<ProfileSelector apply="b" workspace={{online:true,data:{profile,profiles:[{id:"a",name:"A"},{id:"b",name:"B"}]}}}/>);
 if(location.pathname==="/profiles")window.profile("a");
 else root.render(<Portal api={api} me={me} token=""/>);
 `,
  },
  inject: [resolve(root, "src/ui/styles/global.mjs")],
  bundle: true,
  write: false,
  outdir: "out",
}).outputFiles;
const script = bundle.find((file) => file.path.endsWith(".js")).text;
const styles = bundle.find((file) => file.path.endsWith(".css")).text;

export async function open(page, path, handle) {
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.routeWebSocket("**/ws/portal", () => {});
  await page.route("**/*", async (route) => {
    const request = route.request();
    if (request.isNavigationRequest())
      return route.fulfill({
        contentType: "text/html",
        body: '<!doctype html><meta name="viewport" content="width=device-width"><div id="root"></div>',
      });
    const key = new URL(request.url()).pathname
      .slice("/api/portal".length)
      .replace(/^(\/workspaces\/[^/]+)\/layout$/, "$1");
    const response = await handle?.(key, request);
    if (response) return route.fulfill(response);
    const defaults = {
      "/preferences": {},
      "/notifications/page/all/0": {
        items: [],
        total: 0,
        unread: {},
        revision: "empty",
      },
      "/workspaces": [{ name: "Alpha", id: "a", kind: "local" }],
      "/workspaces/a": { services: [] },
      "/operations": [
        {
          id: "job",
          workspace: "a",
          action: "up",
          actor: "local",
          status: "running",
          created: 1,
        },
      ],
    };
    await route.fulfill({ json: defaults[key] ?? [] });
  });
  await page.goto("http://localhost" + path);
  await page.addStyleTag({ content: styles });
  await page.addScriptTag({ content: script });
  return errors;
}
