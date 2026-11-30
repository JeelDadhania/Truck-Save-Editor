// One-command release: raises the version everywhere, commits, tags and pushes.
//   npm run release patch        0.9.3 -> 0.9.4
//   npm run release minor        0.9.3 -> 0.10.0
//   npm run release major        0.9.3 -> 1.0.0
//   npm run release 1.0.0        set an exact version
// Add --dry to see what would happen without changing anything, --no-push to stop before pushing.
// Pushing the tag is what makes GitHub build, sign and publish the release.
import { readFileSync, writeFileSync } from "node:fs";
import { execSync } from "node:child_process";

const args = process.argv.slice(2);
const dry = args.includes("--dry");
const noPush = args.includes("--no-push");
const what = args.find((a) => !a.startsWith("--"));
const sh = (cmd) => execSync(cmd, { stdio: "pipe" }).toString().trim();
const fail = (msg) => { console.error("\n" + msg + "\n"); process.exit(1); };

if (!what) fail("Say what to raise: patch, minor, major, or an exact version like 1.0.0.");

const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const current = conf.version;
const [maj, min, pat] = current.split(".").map(Number);
let next;
if (what === "patch") next = `${maj}.${min}.${pat + 1}`;
else if (what === "minor") next = `${maj}.${min + 1}.0`;
else if (what === "major") next = `${maj + 1}.0.0`;
else if (/^\d+\.\d+\.\d+$/.test(what)) next = what;
else fail(`"${what}" is not patch, minor, major or a version like 1.2.3.`);

const newer = (a, b) => { const x = a.split(".").map(Number), y = b.split(".").map(Number); for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i]; return false; };
if (!newer(next, current)) fail(`The new version ${next} must be higher than the current ${current}, or the app will not offer the update.`);

console.log(`Version ${current} -> ${next}${dry ? "  (dry run, nothing is changed)" : ""}`);

if (!dry) {
  if (sh("git status --porcelain")) fail("There are uncommitted changes. Commit or stash them first, so the release holds exactly what you tested.");
  if (sh("git rev-parse --abbrev-ref HEAD") !== "main") fail("Switch to the main branch first.");
  if (sh(`git tag -l v${next}`)) fail(`The tag v${next} already exists.`);
}

// every place the version lives: [file, pattern, replacement]
const edits = [
  ["package.json", /("version":\s*")[^"]+(")/, `$1${next}$2`],
  ["package-lock.json", /("name":\s*"truck-save-editor",\s*"version":\s*")[^"]+(")/, `$1${next}$2`],
  ["src-tauri/tauri.conf.json", /("version":\s*")[^"]+(")/, `$1${next}$2`],
  ["src-tauri/Cargo.toml", /^(version\s*=\s*")[^"]+(")/m, `$1${next}$2`],
  ["Cargo.lock", /(name = "truck-save-editor"\r?\nversion = ")[^"]+(")/, `$1${next}$2`],
];
for (const [file, re, to] of edits) {
  const text = readFileSync(file, "utf8");
  if (!re.test(text)) fail(`Could not find the version in ${file}.`);
  console.log(`  ${file}`);
  if (!dry) writeFileSync(file, text.replace(re, to));
}

// move the "Unreleased" notes under the new version, so the release page shows them
if (!dry) {
  const text = readFileSync("CHANGELOG.md", "utf8");
  const day = new Date().toISOString().slice(0, 10);
  if (/^## Unreleased\s*$/m.test(text)) {
    const body = text.split(/^## Unreleased\s*$/m)[1].split(/^## /m)[0];
    if (!body.trim()) console.warn("  CHANGELOG.md: Unreleased is empty, so the release page will have no notes.");
    writeFileSync("CHANGELOG.md", text.replace(/^## Unreleased\s*$/m, `## Unreleased

## ${next} (${day})`));
    console.log("  CHANGELOG.md");
  } else console.warn("  CHANGELOG.md has no Unreleased section, so the release page will have no notes.");
}

if (dry) process.exit(0);

sh(`git commit -am "Version ${next}"`);
sh(`git tag v${next}`);
console.log(`Committed and tagged v${next}.`);
if (noPush) {
  console.log(`Not pushed. When ready:\n  git push\n  git push origin v${next}`);
} else {
  sh("git push");
  sh(`git push origin v${next}`);
  console.log(`Pushed. GitHub is building v${next} now (about 10 minutes): https://github.com/JeelDadhania/Truck-Save-Editor/actions`);
}
