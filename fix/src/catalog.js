import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

// Only describe services the public build already advertises at this origin.
export function catalogs(root, origin, put) {
  const linkset = [],
    entries = [];
  function card(path) {
    const file = join(root, path);
    if (!existsSync(file)) return;
    try {
      return JSON.parse(readFileSync(file, "utf8"));
    } catch {
      return;
    }
  }
  function include(path, type, name, endpoint, description) {
    if (!name || typeof endpoint !== "string" || !endpoint.trim()) return;
    let url;
    try {
      url = new URL(endpoint, origin);
    } catch {
      return;
    }
    if (url.origin !== origin || url.username || url.password || url.search || url.hash) return;
    linkset.push({ anchor: url.href, "service-desc": [{ href: origin + path, type }] });
    if (type !== "application/vnd.oai.openapi+json")
      entries.push({
        identifier: origin + path,
        displayName: name,
        description: description || name,
        type,
        url: origin + path,
      });
  }
  const api = card("/openapi.json");
  if (api?.openapi && Object.keys(api.paths || {}).length)
    include(
      "/openapi.json",
      "application/vnd.oai.openapi+json",
      api.info?.title,
      api.servers?.[0]?.url || "/",
    );
  const mcp = card("/.well-known/mcp/server-card.json");
  if (mcp?.protocolVersion)
    include(
      "/.well-known/mcp/server-card.json",
      "application/mcp-server-card+json",
      mcp.serverInfo?.name,
      mcp.transport?.endpoint,
      mcp.description,
    );
  const a2a = card("/.well-known/agent-card.json");
  if (a2a?.skills?.length)
    include(
      "/.well-known/agent-card.json",
      "application/a2a-agent-card+json",
      a2a.name,
      a2a.supportedInterfaces?.[0]?.url || a2a.url,
      a2a.description,
    );
  if (linkset.length) put(".well-known/api-catalog", JSON.stringify({ linkset }, null, 2) + "\n");
  if (entries.length)
    put(
      ".well-known/ai-catalog.json",
      JSON.stringify(
        {
          specVersion: "1.0",
          host: { displayName: new URL(origin).hostname, identifier: origin, url: origin },
          entries,
        },
        null,
        2,
      ) + "\n",
    );
}
