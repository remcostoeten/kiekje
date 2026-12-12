import { existsSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const DOCS_DIR = fileURLToPath(new URL("../public/docs", import.meta.url));

function isFile(path: string) {
  return existsSync(path) && statSync(path).isFile();
}

/**
 * Resolve a `/docs` URL path to the built VitePress file that serves it.
 *
 * @name resolveDocsPath
 * @description The docs use clean URLs, so `/docs/guide/install` lives in `install.html` and `/docs` in `index.html`.
 * @example
 * resolveDocsPath("/docs/guide/install"); // "/docs/guide/install.html"
 */
export function resolveDocsPath(pathname: string) {
  const trimmed = pathname.replace(/\/+$/, "");
  const relative = trimmed.slice("/docs".length);
  if (relative === "") return "/docs/index.html";
  if (isFile(`${DOCS_DIR}${relative}`)) return null;
  if (isFile(`${DOCS_DIR}${relative}.html`)) return `/docs${relative}.html`;
  if (isFile(`${DOCS_DIR}${relative}/index.html`)) return `/docs${relative}/index.html`;
  return null;
}

/** Serves the built docs with clean URLs under `vite dev`, where public files are only matched by exact name. */
export function docsDevPlugin(): Plugin {
  return {
    name: "kiekje-docs-dev",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req, _res, next) => {
        const url = new URL(req.url ?? "/", "http://localhost");
        if (url.pathname === "/docs" || url.pathname.startsWith("/docs/")) {
          const target = resolveDocsPath(url.pathname);
          if (target) req.url = `${target}${url.search}`;
        }
        next();
      });
    },
  };
}
