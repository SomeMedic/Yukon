import { execFileSync } from "node:child_process";
import { lstatSync, readFileSync, readlinkSync } from "node:fs";
import { fileURLToPath } from "node:url";

process.chdir(fileURLToPath(new URL("../", import.meta.url)));
const git = (...args) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 8 << 20 });
const files = git("ls-files", "-z").split("\0").filter(Boolean);
const former = ["ard", "ia"].join("");
const brand = new RegExp("(?<!gu)(?<!lomb)(?<!c)(?<!cle)" + former, "i");
function containsBrand(text) {
  if (brand.test(text)) return true;
  if (!text.includes("%")) return false;
  const decoded = text.replace(/%(?:25)*([0-9a-f]{2})/gi, (_, hex) => String.fromCharCode(parseInt(hex, 16)));
  return brand.test(decoded);
}
const encoded = [former, former[0].toUpperCase() + former.slice(1), former.toUpperCase()]
  .flatMap(name => [Buffer.from(name), Buffer.from(name, "utf16le"), Buffer.from(name, "utf16le").swap16()]);
const errors = [];
for (const path of files) {
  if (containsBrand(path)) errors.push(path);
  const stat = lstatSync(path);
  if (stat.isSymbolicLink() && containsBrand(readlinkSync(path))) errors.push(path);
  if (!stat.isFile()) continue;
  const bytes = readFileSync(path);
  if (bytes.subarray(0, 8192).includes(0)) {
    if (encoded.some(name => bytes.includes(name))) errors.push(path);
  } else if (containsBrand(bytes.toString("utf8"))) {
    errors.push(path);
  }
}
const assets = [
  "assets/brand/yukon/source/Yukon-08-02.png",
  "assets/brand/yukon/source/app-icon.svg",
  "crates/yukon-ui/assets/yukon-mark.svg",
  "crates/yukon-ui/assets/app-icon.png",
  "scripts/windows/engine/inputs/Yukon.ico",
  "apps/android/store/icon-512.png",
  "apps/site/public/favicon.png",
];
for (const path of assets) {
  if (!files.includes(path)) errors.push(path);
}
for (const path of ["crates/yukon-app/resources/Info.plist", "crates/yukon-app/resources/release/Info.plist"]) {
  if (!readFileSync(path, "utf8").includes("Yukon")) errors.push(path);
}
if (errors.length) {
  console.error("Check the brand or missing assets in these files", errors);
  process.exitCode = 1;
} else {
  console.log("Yukon brand checks passed for " + files.length + " tracked paths.");
}
