import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));

const source = new URL("../src-tauri/icons/android/", import.meta.url);
const destination = new URL("../src-tauri/gen/android/app/src/main/res/", import.meta.url);
const configPath = new URL("../src-tauri/tauri.conf.json", import.meta.url);
const { productName } = JSON.parse(readFileSync(configPath, "utf8"));
const appLabel = productName.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

cpSync(source, destination, { recursive: true });

const stringsPath = new URL("values/strings.xml", destination);
const strings = readFileSync(stringsPath, "utf8");
const updatedStrings = strings.replace(
  /(<string name="(?:app_name|main_activity_title)">)[^<]*(<\/string>)/g,
  (_match, openingTag, closingTag) => `${openingTag}"${appLabel}"${closingTag}`,
);

if (updatedStrings !== strings) {
  writeFileSync(stringsPath, updatedStrings);
}

// --- sing-box Android binaries (in-app WireGuard runtime) ---
// The Tauri Android project is generated fresh by `android init`, so the
// sing-box cores are fetched (scripts/fetch-sing-box.mjs, skipped when
// already present in src-tauri/binaries/) and copied into the generated
// project's assets dir on every build. The Kotlin side extracts the one
// matching the device ABI to the app's private files dir and execs it;
// the Rust runtime spawns it exactly like the desktop sidecar
// (`sing-box run -c <config>`) with localhost `mixed` inbounds only.
// APK_TARGET comes from the release workflow (aarch64 | universal); only
// the ABIs being built are packaged, so the aarch64 APK grows by one
// binary (~35 MB raw, deflate-compressed inside the APK).
const SING_BOX_ANDROID = {
  "aarch64-linux-android": "arm64",
  "armv7-linux-androideabi": "armv7",
  "x86_64-linux-android": "amd64",
  "i686-linux-android": "386",
};

const apkTarget = process.env.APK_TARGET;
const singBoxTargets =
  apkTarget === "aarch64"
    ? ["aarch64-linux-android"]
    : Object.keys(SING_BOX_ANDROID);
execFileSync("node", ["scripts/fetch-sing-box.mjs", "--targets", singBoxTargets.join(",")], {
  cwd: repoRoot,
  stdio: "inherit",
});

const assetsDir = join(repoRoot, "src-tauri", "gen", "android", "app", "src", "main", "assets");
mkdirSync(assetsDir, { recursive: true });
for (const target of singBoxTargets) {
  const src = join(repoRoot, "src-tauri", "binaries", `sing-box-${target}`);
  const dest = join(assetsDir, `sing-box-${SING_BOX_ANDROID[target]}`);
  if (!existsSync(src)) {
    throw new Error(`[sing-box] expected binary missing after fetch: ${src}`);
  }
  copyFileSync(src, dest);
  console.log(`[sing-box] packaged: ${dest}`);
}
