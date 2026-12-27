import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { session } from "../lib/instance.mjs";
import { launchVariables, scratchInstance } from "../lib/launchEnv.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

const site = join(import.meta.dirname, "fixtures/macos-live");
const files = new Map([["", ["index.html", "text/html"]], ["style.css", ["style.css", "text/css"]], ["check.js", ["check.js", "text/javascript"]]]);
const allowed = {
  owner: ["cancelled", "touch", "password", "missing", "issue"],
  camera: ["stopped", "denied", "unavailable", "error"],
  microphone: ["stopped", "denied", "unavailable", "error"],
  location: ["granted", "denied", "timeout", "unavailable", "error"],
  notifications: ["granted", "denied", "default", "unavailable", "error"],
  screen: ["stopped", "denied", "unavailable", "error"],
};

export function readResult(raw) {
  try {
    const value = JSON.parse(raw);
    if (!value || Object.keys(value).length !== 2 || typeof value.resource !== "string" ||
        !Object.hasOwn(allowed, value.resource) || !allowed[value.resource].includes(value.result)) return null;
    return { resource: value.resource, result: value.result };
  } catch {
    return null;
  }
}

export async function liveSite(onResult) {
  const prefix = "/" + randomUUID() + "/";
  const pages = new Map([...files].map(([key, [file, mime]]) => [prefix + key, { data: readFileSync(join(site, file)), mime }]));
  let host;
  const server = createServer((req, res) => {
    res.setHeader("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'");
    res.setHeader("Cache-Control", "no-store");
    res.setHeader("Referrer-Policy", "no-referrer");
    res.setHeader("X-Content-Type-Options", "nosniff");
    if (req.headers.host !== host || req.headers.cookie || req.headers.authorization) return res.writeHead(403).end();
    const page = pages.get(req.url);
    if (req.method === "GET" && page) {
      res.writeHead(200, { "Content-Type": page.mime + "; charset=utf-8" }).end(page.data);
      if (req.url === prefix + "check.js") onResult({ resource: "page", result: "loaded" });
      return;
    }
    if (req.method !== "POST" || req.url !== prefix + "result" || req.headers.origin !== "http://" + host ||
        req.headers["content-type"] !== "application/json") return res.writeHead(403).end();
    if (!(Number(req.headers["content-length"]) <= 128)) return res.writeHead(413).end();
    let body = "";
    req.setEncoding("utf8");
    req.on("data", chunk => { body += chunk; });
    req.on("end", () => {
      const result = readResult(body);
      if (!result) return res.writeHead(400).end();
      onResult(result);
      res.writeHead(204).end();
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  host = "127.0.0.1:" + server.address().port;
  return { url: "http://" + host + prefix, close: () => { server.close(); server.closeAllConnections(); } };
}

export function liveProfile(url) {
  const parsed = new URL(url);
  assert.equal(parsed.origin + parsed.pathname, url);
  assert.equal(parsed.hostname, "127.0.0.1");
  assert.equal(parsed.protocol, "http:");
  assert.ok(Number(parsed.port) > 0);
  assert.match(parsed.pathname, /^\/[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\/$/);
  return session({
    profiles: [{ name: "Проверка macOS", passwordManager: "yukon" }],
    tabs: [{ id: "consent", url, title: "Проверка macOS" }],
    settings: { cliControl: false, cliPrivateWindows: false, restoreSession: true, searchSuggestions: false,
      browserTheme: "lagoon", warnBeforeQuitting: false },
  });
}

export function launchEnvironment(data) {
  return {
    YUKON_DATA_DIR: data,
    ...launchVariables({ instance: scratchInstance(data, { syncFolder: join(data, "Sync") }) }),
  };
}

async function run() {
  assert.equal(process.platform, "darwin");
  const source = buildPath("build");
  assert.equal(source, realpathSync(source));
  assert.equal(signatureProblem(signatureOf(source)), null);
  const receipt = JSON.parse(readFileSync(join(source, "../Yukon-build.json"), "utf8"));
  assert.equal(createHash("sha256").update(readFileSync(join(source, "Contents/MacOS/yukon"))).digest("hex"), receipt.executableSha256);
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-live-"));
  const bundle = join(data, "Yukon.app");
  let test, active = false;
  try {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    cloneTree(source, bundle);
    execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", bundle]);
    test = await liveSite(row => console.log(JSON.stringify(row)));
    const save = (file, value) => writeFileSync(join(data, file), JSON.stringify(value), { flag: "wx", mode: 0o600 });
    save("session.json", liveProfile(test.url));
    save("onboarding.json", { version: 1, completedAt: 1 });
    save("telemetry.json", { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 });
    const variables = Object.entries(launchEnvironment(data)).flatMap(([k, v]) => ["--env", k + "=" + v]);
    const env = { PATH: "/usr/bin:/bin", HOME: homedir() };
    const app = spawn("/usr/bin/open", ["-n", "-W", ...variables, bundle, "--args", "--disable-sync",
      "--disable-background-networking", "--disable-features=MediaRouter"], { env, stdio: "ignore" });
    active = true;
    const [code] = await once(app, "exit");
    assert.equal(code, 0);
    active = false;
  } finally {
    test?.close();
    if (!active && !existsSync(join(data, "YukonControl.sock"))) {
      if (existsSync(bundle)) assert.ok(forgetAppsChecked([bundle]).ok);
      assert.equal(realpathSync(data), data);
      rmSync(data, { recursive: true });
      console.log(JSON.stringify({ resource: "profile", result: "removed" }));
    } else {
      console.error("Temporary profile retained until the test copy quits.");
      process.exitCode = 1;
    }
  }
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || process.argv[2] !== "--interactive") {
    console.error("scripts/agent/locked pointer --wait 60 -- node scripts/verification/macos-live.mjs --interactive");
    process.exitCode = 2;
  } else {
    await run();
  }
}
