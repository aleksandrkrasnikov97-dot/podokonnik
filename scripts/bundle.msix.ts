import { execSync } from "child_process";
import fs from "fs";
import os from "os";
import path from "path";
import yargs from "yargs";
import { hideBin } from "yargs/helpers";

import packageJson from "../package.json";
import process from "node:process";

async function getArgs() {
  const argv = await yargs(hideBin(process.argv)).option("target", {
    type: "string",
    description: "target to get the files from",
    default: "release",
  }).argv;
  return {
    target: argv.target,
  };
}

const [major, minor, patch, pre, _build_number] = packageJson.version.split(/[\.\+\-]/);
if (major === undefined || minor === undefined || patch === undefined) {
  throw new Error("Invalid package version");
}

const { target } = await getArgs();

// Determine architecture for MSIX naming
const archMap: Record<string, string> = {
  "x86_64-pc-windows-msvc": "x64",
  "aarch64-pc-windows-msvc": "arm64",
};
const arch = archMap[target] || "x64";

const outDir = target === "release" ? "target/release" : `target/${target}/release`;

console.info(`Building MSIX for ${arch}...`);
const buildFolder = `${outDir}/msix`;
const bundleFolder = `${outDir}/bundle/msix`;

fs.rmSync(buildFolder, { recursive: true, force: true }); // clean up
fs.mkdirSync(buildFolder, { recursive: true });
fs.mkdirSync(bundleFolder, { recursive: true });

// we skip revision here because greater numbers than 65535 are not supported on msix
const appxPackageVersion = `${major}.${minor}.${patch}.0`;
const fileVersion = pre ? packageJson.version : appxPackageVersion;
const installer_msix_path = path.resolve(`${bundleFolder}/Podokonnik_${fileVersion}_${arch}.msix`);

// Подоконник: имя пакета и издатель — из Partner Center (Приложения и игры → Подоконник → Product identity,
// Store ID 9NCG91X92GST). Это не секрет: значения видны в любом установленном пакете.
const identityName = process.env.PK_STORE_IDENTITY || "Krasnenkiy.41826DFC929D4";
const publisher = process.env.PK_STORE_PUBLISHER || "CN=F2001ABD-8398-4DF6-B146-D7410790D823";
const publisherDisplay = process.env.PK_STORE_PUBLISHER_NAME || "Krasnenkiy";
const xmlEscape = (v: string) =>
  v.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// Add manifest
const manifest = fs
  .readFileSync("src/templates/AppxManifest.xml", "utf-8")
  .replaceAll("{{version}}", appxPackageVersion)
  .replaceAll("{{architecture}}", arch)
  .replaceAll("{{identity_name}}", xmlEscape(identityName))
  .replaceAll("{{publisher_display}}", xmlEscape(publisherDisplay))
  .replaceAll("{{publisher}}", xmlEscape(publisher));
fs.writeFileSync(`${buildFolder}/AppxManifest.xml`, manifest);

// Add binaries
fs.copyFileSync(`${outDir}/seelen-ui.exe`, `${buildFolder}/seelen-ui.exe`);
fs.copyFileSync(`${outDir}/slu-service.exe`, `${buildFolder}/slu-service.exe`);
fs.copyFileSync(`${outDir}/slu.exe`, `${buildFolder}/slu.exe`);

// add pdb files if debug
if ((pre || target === "release") && fs.existsSync(`${outDir}/seelen_ui.pdb`)) {
  fs.copyFileSync(`${outDir}/seelen_ui.pdb`, `${buildFolder}/seelen_ui.pdb`);
}

// dlls
fs.copyFileSync(`${outDir}/sluhk.dll`, `${buildFolder}/sluhk.dll`);
// Подоконник: помощник «вернуть как было» (панель задач Windows и т. п.)
if (fs.existsSync(`${outDir}/podokonnik-restore.exe`)) {
  fs.copyFileSync(`${outDir}/podokonnik-restore.exe`, `${buildFolder}/podokonnik-restore.exe`);
}

// integrity files
fs.copyFileSync(`${outDir}/SHA256SUMS`, `${buildFolder}/SHA256SUMS`);
fs.copyFileSync(`${outDir}/SHA256SUMS.sig`, `${buildFolder}/SHA256SUMS.sig`);

// Add resources
fs.cpSync("src/static", `${buildFolder}/static`, { recursive: true });

if (os.platform() !== "win32") {
  throw new Error("MSIX bundling is only supported on Windows");
}

const sdkBinRoot = "C:\\Program Files (x86)\\Windows Kits\\10\\bin";
const sdkVersion = fs
  .readdirSync(sdkBinRoot)
  .filter((d) => /^\d+\.\d+\.\d+\.\d+$/.test(d))
  .sort((a, b) => {
    const toNum = (v: string) =>
      v
        .split(".")
        .map(Number)
        .reduce((acc, n) => acc * 100000 + n, 0);
    return toNum(b) - toNum(a);
  })[0];

if (!sdkVersion) {
  throw new Error(
    "Windows SDK not found. Install it from https://developer.microsoft.com/windows/downloads/windows-sdk/",
  );
}

const sdkBin = path.join(sdkBinRoot, sdkVersion, "x64");
const makeappx = path.join(sdkBin, "makeappx.exe");
const signtool = path.join(sdkBin, "signtool.exe");
console.info(`Using Windows SDK ${sdkVersion} at ${sdkBin}`);

try {
  // create installer bundle
  let out = execSync(`"${makeappx}" pack /d "${buildFolder}" /p "${installer_msix_path}" /nv /o`);
  console.info(out.toString());

  // Подоконник: для магазина подпись не нужна — Microsoft Store подписывает пакет сам.
  // Локальная тестовая подпись — только если рядом лежит свой сертификат.
  if (fs.existsSync(".cert/Podokonnik.pfx")) {
    let out2 = execSync(
      `"${signtool}" sign /fd SHA256 /f ".cert/Podokonnik.pfx" /p "${process.env.PK_CERT_PASSWORD ?? ""}" /tr http://time.certum.pl /td sha256 "${installer_msix_path}"`,
    );
    console.info(out2.toString());
  }
} catch (error) {
  console.error("\n\n", error?.toString());
  process.exit(1);
}
