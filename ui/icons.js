// Simple line icons drawn for this app (no game artwork). 48x48 viewBox.
const SKILL_ICONS = {
  adr: '<path d="M24 5c3 7 10 11 10 19a10 10 0 0 1-20 0c0-4 2-7 5-10 0 4 2 6 4 6-1-6-1-11 1-15z"/><path d="M24 42v-8"/>',
  long_dist: '<path d="M19 44c0-13 12-12 12-22S19 14 19 4"/><path d="M13 10l6-6 6 6M25 38l6 6 6-6"/>',
  heavy: '<path d="M24 5l5.5 12 13 1.5-9.7 8.8 2.7 12.9L24 33l-11.5 7.2 2.7-12.9-9.7-8.8 13-1.5z"/>',
  fragile: '<path d="M14 5h20l-2 15a8 8 0 0 1-16 0z"/><path d="M24 28v13M15 43h18"/>',
  urgent: '<circle cx="24" cy="25" r="16"/><path d="M24 15v11l8 5M19 5h10"/>',
  mechanical: '<path d="M9 39C8 19 20 8 41 8c0 22-11 32-32 31z"/><path d="M9 39L29 19"/>',
};

function skillIcon(key, size = 44) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 48 48");
  s.setAttribute("width", size);
  s.setAttribute("height", size);
  s.setAttribute("fill", "none");
  s.setAttribute("stroke", "currentColor");
  s.setAttribute("stroke-width", "2.6");
  s.setAttribute("stroke-linecap", "round");
  s.setAttribute("stroke-linejoin", "round");
  s.innerHTML = SKILL_ICONS[key] || "";
  return s;
}

// Hazard classes in the order of the skill's bits (1, 2, 4, 8, 16, 32).
const ADR_CLASSES = [
  { name: "Explosives", n: "1", bg: "#f2994a", fg: "#1a0f00" },
  { name: "Gases", n: "2", bg: "#27ae60", fg: "#04170b" },
  { name: "Flammable liquids", n: "3", bg: "#eb5757", fg: "#1c0505" },
  { name: "Dangerous when wet", n: "4", bg: "#2f80ed", fg: "#041227" },
  { name: "Toxic substances", n: "6", bg: "#f2f2f2", fg: "#222" },
  { name: "Corrosive substances", n: "8", bg: "#3a3f4b", fg: "#f2f2f2" },
];

function adrTile(c, on) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 48 48");
  s.setAttribute("width", 46);
  s.setAttribute("height", 46);
  s.innerHTML = `<rect x="8" y="8" width="32" height="32" rx="3" transform="rotate(45 24 24)" fill="${c.bg}" stroke="${on ? "#ffd479" : "#555b69"}" stroke-width="2.5"/>`
    + `<text x="24" y="29" text-anchor="middle" font-size="15" font-weight="800" font-family="Segoe UI, sans-serif" fill="${c.fg}">${c.n}</text>`;
  return s;
}

const AVATAR_PLACEHOLDER = '<svg viewBox="0 0 48 48" width="100%" height="100%" fill="currentColor"><circle cx="24" cy="18" r="9"/><path d="M6 44c1-11 9-16 18-16s17 5 18 16z"/></svg>';

const LEVEL_NAMES = [[0, "Newbie", "#e0e0e0"], [5, "Enthusiast", "#45c294"], [10, "Workhorse", "#75baea"], [15, "Entrepreneur", "#3a88f4"], [20, "Master", "#8f7bff"],
  [25, "Instructor", "#da9356"], [30, "Elite", "#f58493"], [40, "King of the Road", "#c99ef2"], [50, "Legend", "#c2f9ff"], [100, "Divine Champion", "#f1dea5"]];
const levelTitle = (l) => LEVEL_NAMES.filter(([n]) => n <= l).pop();
const stepOf = (steps, i) => steps[i] ?? steps[steps.length - 1];
function levelOf(steps, xp) { let l = 0, t = 0; for (;;) { t += stepOf(steps, l); if (xp < t) return l; l++; } }
function xpStart(steps, l) { let t = 0; for (let i = 0; i < l; i++) t += stepOf(steps, i); return t; }
const xpTopOf = (steps, l) => xpStart(steps, l) + stepOf(steps, l) - 1; // same rule as the old tool's level buttons
