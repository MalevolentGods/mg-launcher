// Run with the two account modules as arguments. Each needs its own installed
// dependencies. Only the ignored Rust test can route to these loopback ports.
import { pathToFileURL } from "node:url";
import { createServer } from "node:http";
import { once } from "node:events";
import { spawn } from "node:child_process";
import assert from "node:assert/strict";

const cleanup = [];
async function serve(path) {
  const { accounts } = await import(pathToFileURL(path));
  let pin;
  const auth = accounts(":memory:", async (_, code) => {
    pin = code;
  });
  const server = createServer((req, res) => auth.request(req, res));
  cleanup.push(() => {
    server.close();
    auth.close();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = server.address().port;
  async function register(extra) {
    const res = await fetch("http://127.0.0.1:" + port + "/account", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        action: "register",
        email: "player@example.org",
        ...extra,
      }),
    });
    return res.json();
  }
  assert.ok((await register({})).sent);
  assert.ok(
    (await register({ code: pin, password: "an isolated test account!1" }))
      .session,
  );
  return String(port);
}
try {
  const original = await serve(process.argv[2]);
  const updated = await serve(process.argv[3]);
  const test = spawn(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--features",
      "preview",
      "--lib",
      "account_server_matrix",
      "--",
      "--ignored",
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        MG_ORIGINAL_PORT: original,
        MG_UPDATED_PORT: updated,
      },
    },
  );
  const [code] = await once(test, "exit");
  process.exitCode = code ?? 1;
} finally {
  for (const close of cleanup) close();
}
