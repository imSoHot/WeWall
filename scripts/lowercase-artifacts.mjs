// 构建后把产物文件名里的 WeWall 统一改成小写 wewall。
// productName 保留 WeWall 是为了让 Windows「应用和功能」/开始菜单显示驼峰，
// 但安装包文件名按约定使用全小写。
import { readdir, rename } from "node:fs/promises";
import { join, dirname, basename } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const bundleDir = join(root, "src-tauri", "target", "release", "bundle");

const subdirs = ["nsis", "msi", "appimage", "deb", "rpm", "macos", "dmg"];
let count = 0;

for (const sub of subdirs) {
  const dir = join(bundleDir, sub);
  let entries;
  try {
    entries = await readdir(dir, { withFileTypes: true });
  } catch {
    continue;
  }
  for (const entry of entries) {
    if (!entry.isFile() || !entry.name.includes("WeWall")) continue;
    const from = join(dir, entry.name);
    const to = join(dir, entry.name.replaceAll("WeWall", "wewall"));
    if (from === to) continue;
    await rename(from, to);
    console.log(`renamed: ${entry.name} -> ${basename(to)}`);
    count += 1;
  }
}

console.log(count > 0 ? `done: ${count} file(s) lowercased` : "done: no artifact needed lowercasing");
