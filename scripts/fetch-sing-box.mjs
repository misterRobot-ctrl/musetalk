import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { join, resolve } from "node:path";

const SING_BOX_VERSION = "1.11.4";
// Pinned SHA-256 hashes for the sing-box release archives and the binaries
// inside them. The SagerNet v1.11.4 GitHub release publishes no checksums
// asset, so these hashes were computed on 2026-12-12 from archives
// downloaded directly from the official release URLs:
//   https://github.com/SagerNet/sing-box/releases/download/v1.11.4/<archive>
// When bumping SING_BOX_VERSION, re-download every archive from the
// official release and update BOTH hashes per target; the fetch fails
// closed on any mismatch or missing pin.
const TARGET_ASSETS = {
  "aarch64-apple-darwin": {
    archive: `sing-box-${SING_BOX_VERSION}-darwin-arm64.tar.gz`,
    archiveSha256: "f4349633befd75c972a5a958cbfb6236a1e20b585425ae7c3ec73e5fa29217c5",
    binarySha256: "d1fdaf08a027a9895119904bbea5b34a271832438d957ee3dcf4973fbbf86812",
    binName: "sing-box",
    outName: "sing-box-aarch64-apple-darwin",
    isZip: false,
  },
  "x86_64-apple-darwin": {
    archive: `sing-box-${SING_BOX_VERSION}-darwin-amd64.tar.gz`,
    archiveSha256: "ba5ee4d4630b6cb36c24f0f33d7f9b790b185eceebc74818ca6ff1283bd5e94b",
    binarySha256: "8fc54b4e50e5a3a7c148c2ebce8fec48d0a2cd04b9b863af7a2799465716e738",
    binName: "sing-box",
    outName: "sing-box-x86_64-apple-darwin",
    isZip: false,
  },
  "x86_64-pc-windows-msvc": {
    archive: `sing-box-${SING_BOX_VERSION}-windows-amd64.zip`,
    archiveSha256: "8a681dbd6fa84f03d41e9e8637a8ff4df3d1d209556585ebf004b48325f9d70e",
    binarySha256: "6a96a3ec33560eda6c9d3260722c67838dd348d69a14c0e88108c29aef71397c",
    binName: "sing-box.exe",
    outName: "sing-box-x86_64-pc-windows-msvc.exe",
    isZip: true,
  },
  "x86_64-unknown-linux-gnu": {
    archive: `sing-box-${SING_BOX_VERSION}-linux-amd64.tar.gz`,
    archiveSha256: "0bb762ef286b36c2016d9107fc1f089be7a75f6d579b33f067d31e696c05927e",
    binarySha256: "40b0e58d7eb233cad5dbae1c362d4a14a62d32d112f34d10682fbc25b50e07e1",
    binName: "sing-box",
    outName: "sing-box-x86_64-unknown-linux-gnu",
    isZip: false,
  },
  "aarch64-linux-android": {
    archive: `sing-box-${SING_BOX_VERSION}-android-arm64.tar.gz`,
    archiveSha256: "fb6c05a3647eb4dbcb18763133cddb3090a786f40be8dab9eecc00920bb1f37f",
    binarySha256: "8886abaf0d2e87f6cf71ad17f801b484ab7e378fb7d4c7e7adce1094bfd3c89f",
    binName: "sing-box",
    outName: "sing-box-aarch64-linux-android",
    isZip: false,
  },
  "armv7-linux-androideabi": {
    archive: `sing-box-${SING_BOX_VERSION}-android-armv7.tar.gz`,
    archiveSha256: "1a39b9b0fa4c32772292370122b2829ea2709af5c4d4c584a07fcfe8f67443fe",
    binarySha256: "e904d4031db9ff5c0b1666bac9ba2f34c5ba9f4ae92341b60dc4e7bae55493d2",
    binName: "sing-box",
    outName: "sing-box-armv7-linux-androideabi",
    isZip: false,
  },
  "x86_64-linux-android": {
    archive: `sing-box-${SING_BOX_VERSION}-android-amd64.tar.gz`,
    archiveSha256: "aca697d62524910ab0683f0adf10fbf9a3bdefd71a4a83e6fed520d6b3796d7f",
    binarySha256: "d0409e12b2d9f7f264b446ee83c8931fe81160a6552612871f977ed8175abd47",
    binName: "sing-box",
    outName: "sing-box-x86_64-linux-android",
    isZip: false,
  },
  "i686-linux-android": {
    archive: `sing-box-${SING_BOX_VERSION}-android-386.tar.gz`,
    archiveSha256: "92dbff9cec491da689d6768e46cd1259270a81fdd8942d91bfbe10cc1b5b63ce",
    binarySha256: "eacc8143c64bc35a52cdbaa3d27d2fbe7024099086f7c90c37ee5eb32d3d0f21",
    binName: "sing-box",
    outName: "sing-box-i686-linux-android",
    isZip: false,
  },
};

function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function verifySha256(bytes, expected, label) {
  const actual = sha256Hex(bytes);
  if (actual !== expected) {
    throw new Error(
      `[sing-box] SHA-256 mismatch for ${label}: expected ${expected}, got ${actual}. ` +
        "Refusing to use an unverified sing-box binary."
    );
  }
}

function defaultHostTargets() {
  if (process.platform === "darwin") {
    return process.arch === "arm64" ? ["aarch64-apple-darwin"] : ["x86_64-apple-darwin"];
  }
  if (process.platform === "win32") {
    return ["x86_64-pc-windows-msvc"];
  }
  return [];
}

function parseTargetsArg(argv) {
  const idx = argv.indexOf("--targets");
  if (idx >= 0 && argv[idx + 1]) {
    return argv[idx + 1]
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
  }
  return defaultHostTargets();
}

async function fetchBinaryForTarget(target, binDir) {
  const spec = TARGET_ASSETS[target];
  if (!spec) {
    throw new Error(`Unsupported sing-box target triple: ${target}`);
  }
  if (!spec.archiveSha256 || !spec.binarySha256) {
    throw new Error(
      `[sing-box] no pinned SHA-256 for target ${target}; refusing to fetch an unverified binary`
    );
  }
  const destPath = join(binDir, spec.outName);
  if (existsSync(destPath) && statSync(destPath).size > 1024 * 1024) {
    // A pre-existing binary is only trusted if it matches the pinned hash;
    // otherwise fall through and re-download a verified copy.
    if (sha256Hex(readFileSync(destPath)) === spec.binarySha256) {
      console.log(`[sing-box] already present (SHA-256 verified): ${destPath}`);
      return;
    }
    console.warn(
      `[sing-box] existing ${destPath} does not match the pinned SHA-256; re-downloading`
    );
  }

  const url = `https://github.com/SagerNet/sing-box/releases/download/v${SING_BOX_VERSION}/${spec.archive}`;
  console.log(`[sing-box] downloading ${url}`);
  const resp = await fetch(url, { redirect: "follow" });
  if (!resp.ok) {
    throw new Error(`Failed to download ${url}: HTTP ${resp.status}`);
  }
  const bytes = Buffer.from(await resp.arrayBuffer());
  verifySha256(bytes, spec.archiveSha256, spec.archive);
  const tmpDir = join(binDir, `.tmp-${target}`);
  rmSync(tmpDir, { recursive: true, force: true });
  mkdirSync(tmpDir, { recursive: true });

  const archivePath = join(tmpDir, spec.archive);
  const { writeFileSync, copyFileSync } = await import("node:fs");
  writeFileSync(archivePath, bytes);

  try {
    if (spec.isZip) {
      if (process.platform === "win32") {
        try {
          execFileSync("tar", ["-xf", archivePath, "-C", tmpDir], { stdio: "inherit" });
        } catch {
          execFileSync(
            "powershell",
            [
              "-NoProfile",
              "-Command",
              `Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::ExtractToDirectory('${archivePath.replaceAll("'", "''")}', '${tmpDir.replaceAll("'", "''")}')`,
            ],
            { stdio: "inherit" }
          );
        }
      } else {
        execFileSync("unzip", ["-oq", archivePath, "-d", tmpDir], { stdio: "inherit" });
      }
    } else {
      execFileSync("tar", ["-xzf", archivePath, "-C", tmpDir], { stdio: "inherit" });
    }
    const innerFolder = spec.archive.replace(/(\.tar\.gz|\.zip)$/, "");
    const extracted = join(tmpDir, innerFolder, spec.binName);
    if (!existsSync(extracted)) {
      throw new Error(`Expected binary not found in archive: ${extracted}`);
    }
    verifySha256(readFileSync(extracted), spec.binarySha256, spec.binName);
    copyFileSync(extracted, destPath);
    if (!spec.isZip) {
      chmodSync(destPath, 0o755);
    }
    console.log(`[sing-box] ready: ${destPath}`);
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
}

async function main() {
  const targets = parseTargetsArg(process.argv.slice(2));
  if (targets.length === 0) {
    console.log("[sing-box] no targets to fetch on this platform");
    return;
  }
  const binDir = resolve(process.cwd(), "src-tauri", "binaries");
  mkdirSync(binDir, { recursive: true });
  for (const target of targets) {
    await fetchBinaryForTarget(target, binDir);
  }
  if (process.platform === "darwin") {
    const arm64Bin = join(binDir, "sing-box-aarch64-apple-darwin");
    const x64Bin = join(binDir, "sing-box-x86_64-apple-darwin");
    const universalBin = join(binDir, "sing-box-universal-apple-darwin");
    if (existsSync(arm64Bin) && existsSync(x64Bin)) {
      execFileSync("lipo", ["-create", "-output", universalBin, arm64Bin, x64Bin], {
        stdio: "inherit",
      });
      chmodSync(universalBin, 0o755);
      console.log(`[sing-box] ready: ${universalBin}`);
    }
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
