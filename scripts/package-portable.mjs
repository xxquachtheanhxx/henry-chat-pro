import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const output = join(root, "dist-portable");
const portable = join(output, "Henry Chat Pro Portable");
const filename = "Henry Chat Pro Portable.exe";
const marker = "portable.flag";
const archive = join(output, "Henry-Chat-Pro-Portable-Windows-x64.zip");
const skipBuild = process.argv.includes("--skip-build");
const target = join(root, "src-tauri", "target", ...(skipBuild ? [] : ["portable"]));

function run(command, args, env = process.env) {
  const result = spawnSync(command, args, { cwd: root, env, stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

if (!skipBuild) {
  run(process.execPath, [
    join(root, "node_modules", "@tauri-apps", "cli", "tauri.js"),
    "build", "--no-bundle", "--", "--locked",
  ], { ...process.env, CARGO_TARGET_DIR: target });
}

mkdirSync(portable, { recursive: true });
copyFileSync(join(target, "release", "henry-chat-pro.exe"), join(portable, filename));
writeFileSync(join(portable, marker), "Henry Chat Pro portable\n");
run("tar.exe", ["-a", "-cf", archive, "-C", portable, filename, marker]);
console.log(archive);
