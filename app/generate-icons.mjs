import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createRequire } from "node:module";

const cli = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
const source = "src/assets/voiceready.svg";
const temp = mkdtempSync(join(tmpdir(), "voiceready-icons-"));
const generate = (file, ...args) => execFileSync(process.execPath, [cli, "icon", file, "-o", temp, ...args]);
try {
  generate(source);
  for (const name of ["32x32.png", "64x64.png", "128x128.png", "128x128@2x.png", "icon.png", "icon.ico", "icon.icns"]) {
    copyFileSync(join(temp, name), join("src-tauri/icons", name));
  }
  copyFileSync(join(temp, "128x128@2x.png"), "../docs/icon.png");
  const logo = readFileSync(source, "utf8");
  const mask = logo.replace(/<rect[^>]+\/>/, "").replaceAll("url(#voice)", "black").replace('viewBox="0 0 128 128"', 'viewBox="14 14 100 100"');
  for (const [name, svg, size] of [
    ["tray", mask, 44],
    ["tray-active", mask.replace("</svg>", '<circle cx="96" cy="87" r="11"/></svg>'), 44],
    ["tray-recording", logo.replace("</svg>", '<circle cx="103" cy="102" r="20" fill="#ff475e" stroke="white" stroke-width="5"/></svg>'), 32],
  ]) {
    const file = join(temp, `${name}.svg`);
    writeFileSync(file, svg);
    generate(file, "-p", String(size));
    copyFileSync(join(temp, `${size}x${size}.png`), `src-tauri/icons/${name}.png`);
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
