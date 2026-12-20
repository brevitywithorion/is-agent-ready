import { spawn, execFile } from "node:child_process";
import { promisify } from "node:util";
import { once } from "node:events";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { createServer } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { mkdtempSync, writeFileSync, rmSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";

const exec = promisify(execFile);
const binary =
  process.env.IS_AGENT_READY ||
  fileURLToPath(new URL("../../target/debug/is-agent-ready", import.meta.url));
export async function audit(url) {
  // Level 5 gaps are expected on a static site. Preserve the full report.
  const result = await exec(
    binary,
    ["audit", url, "--level", "5", "--profile", "content", "--commerce", "--json"],
    {
      timeout: 60000,
      maxBuffer: 8000000,
      env: { ...process.env, NO_PROXY: "localhost,127.0.0.1" },
    },
  ).catch((e) => {
    if (e.code === 1 && e.stdout) return e;
    throw e;
  });
  const data = JSON.parse(result.stdout);
  if (data.pages?.[0]?.status?.[0] !== 200)
    throw Error("Preview homepage unavailable: " + JSON.stringify(data.pages?.[0]));
  return data;
}

async function cloudflare(dir, after) {
  const { Miniflare } = await import("miniflare");
  const mf = new Miniflare({
    host: "127.0.0.1",
    port: 0,
    workers: [
      {
        name: "ready",
        modules: true,
        compatibilityDate: "2026-01-01",
        script: after
          ? readFileSync(join(dir, "worker.mjs"), "utf8")
          : "export default {fetch(req,env){return env.ASSETS.fetch(req)}}",
        assets: {
          directory: join(dir, "public"),
          binding: "ASSETS",
          run_worker_first: true,
          routerConfig: { has_user_worker: true, invoke_user_worker_ahead_of_assets: true },
          assetConfig: { not_found_handling: "none" },
        },
      },
    ],
  });
  try {
    return await audit((await mf.ready).origin);
  } finally {
    await mf.dispose();
  }
}

async function freePort() {
  const listener = createServer();
  listener.listen(0, "127.0.0.1");
  await once(listener, "listening");
  const { port } = listener.address();
  await new Promise((resolve) => listener.close(resolve));
  return port;
}
function apacheConfig(dir, after, port, run) {
  const modules = process.env.APACHE_MODULES || "/usr/lib/apache2/modules";
  const names = ["mpm_event", "authz_core", "dir", "mime", "rewrite", "headers"];
  writeFileSync(
    join(run, "mime.types"),
    "text/html html\ntext/plain txt\napplication/xml xml\napplication/json json\n",
  );
  return `ServerRoot "${run}"
ServerName localhost
Listen 127.0.0.1:${port}
PidFile "${run}/server.pid"
ErrorLog "${run}/error.log"
${names.map((n) => "LoadModule " + n + '_module "' + modules + "/mod_" + n + '.so"').join("\n")}
TypesConfig "${run}/mime.types"
DirectoryIndex index.html
DocumentRoot "${dir}/public"
<Directory />
  Require all denied
  AllowOverride None
</Directory>
<Directory "${dir}/public">
  Options FollowSymLinks
  Require all granted
</Directory>
${after ? 'Include "' + dir + '/agent-ready.conf"' : ""}
`;
}

async function localServer(dir, after, stack) {
  const apache = stack === "apache";
  const bin = apache ? process.env.APACHE_BIN || "apache2" : process.env.NGINX_BIN || "nginx";
  if (!/^[a-zA-Z0-9_./ -]+$/.test(dir))
    throw Error("Use an output path without special characters for " + stack);
  const port = await freePort();
  const run = mkdtempSync(join(tmpdir(), "ready-" + stack + "-"));
  const args = apache
    ? ["-f", join(run, "httpd.conf"), "-X"]
    : ["-p", run + "/", "-c", "nginx.conf", "-e", "stderr"];
  const url = "http://127.0.0.1:" + port;
  let child;
  try {
    writeFileSync(
      join(run, apache ? "httpd.conf" : "nginx.conf"),
      apache
        ? apacheConfig(dir, after, port, run)
        : `daemon off;
master_process off;
pid server.pid;
error_log stderr crit;
events {}
http {
  access_log off;
  client_body_temp_path body;
  proxy_temp_path proxy;
  fastcgi_temp_path fastcgi;
  uwsgi_temp_path uwsgi;
  scgi_temp_path scgi;
  types { text/html html; text/plain txt; application/json json; application/xml xml; }
  server {
    listen 127.0.0.1:${port};
    root "${dir}/public";
    ${after ? 'include "' + dir + '/agent-ready.conf";' : ""}
  }
}`,
    );
    await exec(bin, ["-t", ...args]);
    child = spawn(bin, args, { stdio: ["ignore", "ignore", "inherit"] });
    await once(child, "spawn");
    for (let i = 0; i < 80; i++) {
      if (child.exitCode !== null) break;
      try {
        const r = await fetch(url, {
          method: "HEAD",
          redirect: "manual",
          signal: AbortSignal.timeout(500),
        });
        if (r.ok) return await audit(url);
      } catch (e) {
        if (e.cause?.code !== "ECONNREFUSED") throw e;
      }
      await sleep(25);
    }
    throw Error(stack + " did not start");
  } finally {
    if (child?.pid && child.exitCode === null && !child.signalCode) {
      const done = once(child, "exit");
      child.kill();
      await done;
    }
    rmSync(run, { recursive: true, force: true });
  }
}
export const preview = (dir, stack, after) =>
  stack === "cloudflare" ? cloudflare(dir, after) : localServer(dir, after, stack);
