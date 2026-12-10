//! Deterministic SVG, PNG, and animated terminal demo renderer for `paperproof`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Clone, Copy)]
struct Palette {
    bg: &'static str,
    bg_alt: &'static str,
    surface: &'static str,
    surface_alt: &'static str,
    border: &'static str,
    text: &'static str,
    muted: &'static str,
    sky: &'static str,
    sky_bg: &'static str,
    emerald: &'static str,
    emerald_bg: &'static str,
    amber: &'static str,
    amber_bg: &'static str,
    red: &'static str,
    red_bg: &'static str,
    indigo: &'static str,
    indigo_bg: &'static str,
    grid_opacity: &'static str,
}

const DARK: Palette = Palette {
    bg: "#090e1a",
    bg_alt: "#0f172a",
    surface: "#111a2e",
    surface_alt: "#17233b",
    border: "#293548",
    text: "#f1f5f9",
    muted: "#94a3b8",
    sky: "#38bdf8",
    sky_bg: "#0c253a",
    emerald: "#10b981",
    emerald_bg: "#0a2a22",
    amber: "#f59e0b",
    amber_bg: "#312008",
    red: "#ef4444",
    red_bg: "#361118",
    indigo: "#818cf8",
    indigo_bg: "#1b1f44",
    grid_opacity: "0.22",
};

const LIGHT: Palette = Palette {
    bg: "#f8fafc",
    bg_alt: "#f1f5f9",
    surface: "#ffffff",
    surface_alt: "#f1f5f9",
    border: "#cbd5e1",
    text: "#0f172a",
    muted: "#475569",
    sky: "#0284c7",
    sky_bg: "#e0f2fe",
    emerald: "#059669",
    emerald_bg: "#d1fae5",
    amber: "#b45309",
    amber_bg: "#fef3c7",
    red: "#dc2626",
    red_bg: "#fee2e2",
    indigo: "#4f46e5",
    indigo_bg: "#e0e7ff",
    grid_opacity: "0.45",
};

const SANS: &str = "ui-sans-serif, -apple-system, BlinkMacSystemFont, &quot;Segoe UI&quot;, Helvetica, Arial, sans-serif";
const MONO: &str =
    "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, &quot;Liberation Mono&quot;, monospace";

struct SvgAsset {
    rel_path: &'static str,
    content: String,
}

fn render_icon_svg() -> String {
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256" role="img" aria-label="paperproof emblem">
  <defs>
    <linearGradient id="pp-icon-bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#090e1a"/>
      <stop offset="100%" stop-color="#111b30"/>
    </linearGradient>
    <linearGradient id="pp-icon-ring" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#38bdf8"/>
      <stop offset="100%" stop-color="#10b981"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="240" height="240" rx="52" fill="url(#pp-icon-bg)" stroke="#1e293b" stroke-width="4"/>
  <rect x="34" y="34" width="188" height="188" rx="34" fill="#0d1729" stroke="url(#pp-icon-ring)" stroke-width="3.5"/>
  <!-- Stylized dossier page + forensic verification lines -->
  <rect x="64" y="58" width="96" height="124" rx="12" fill="#132138" stroke="#38bdf8" stroke-width="3.5"/>
  <line x1="82" y1="88" x2="140" y2="88" stroke="#10b981" stroke-width="6" stroke-linecap="round"/>
  <line x1="82" y1="114" x2="132" y2="114" stroke="#38bdf8" stroke-width="6" stroke-linecap="round"/>
  <line x1="82" y1="140" x2="118" y2="140" stroke="#ef4444" stroke-width="6" stroke-linecap="round"/>
  <line x1="82" y1="164" x2="124" y2="164" stroke="#94a3b8" stroke-width="5" stroke-linecap="round"/>
  <!-- Archival verification seal -->
  <circle cx="164" cy="158" r="36" fill="#0a2a22" stroke="#10b981" stroke-width="5"/>
  <circle cx="164" cy="158" r="27" fill="none" stroke="#34d399" stroke-width="2" stroke-dasharray="4 4"/>
  <path d="M 149 158 L 160 169 L 181 146" fill="none" stroke="#10b981" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##
        .to_string()
}

fn render_lockup_svg(p: Palette, id_suffix: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 560 96" width="560" height="96" role="img" aria-label="paperproof wordmark">
  <defs>
    <linearGradient id="pp-lk-{id_suffix}" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{sky}"/>
      <stop offset="100%" stop-color="{emerald}"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="80" height="80" rx="20" fill="{surface}" stroke="url(#pp-lk-{id_suffix})" stroke-width="2.5"/>
  <rect x="24" y="21" width="34" height="44" rx="5" fill="{surface_alt}" stroke="{sky}" stroke-width="2"/>
  <line x1="31" y1="32" x2="50" y2="32" stroke="{emerald}" stroke-width="2.6" stroke-linecap="round"/>
  <line x1="31" y1="41" x2="48" y2="41" stroke="{sky}" stroke-width="2.6" stroke-linecap="round"/>
  <line x1="31" y1="50" x2="43" y2="50" stroke="{red}" stroke-width="2.6" stroke-linecap="round"/>
  <circle cx="59" cy="58" r="13" fill="{emerald_bg}" stroke="{emerald}" stroke-width="2.4"/>
  <path d="M 53.5 58 L 57.5 62 L 65 54" fill="none" stroke="{emerald}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>

  <text x="106" y="54" font-family="{SANS}" font-size="43" font-weight="800" fill="{text}" letter-spacing="-0.8">paperproof</text>
  <rect x="364" y="24" width="84" height="28" rx="14" fill="{sky_bg}" stroke="{sky}" stroke-width="1.4"/>
  <text x="406" y="43" text-anchor="middle" font-family="{MONO}" font-size="14" font-weight="700" fill="{sky}">v0.2.0</text>
  <text x="108" y="79" font-family="{MONO}" font-size="12.5" font-weight="600" fill="{muted}">DETERMINISTIC OFFLINE VERIFIER FOR AGENT WORK REPORTS</text>
</svg>"##,
        id_suffix = id_suffix,
        surface = p.surface,
        surface_alt = p.surface_alt,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        sky_bg = p.sky_bg,
        emerald = p.emerald,
        emerald_bg = p.emerald_bg,
        red = p.red,
        SANS = SANS,
        MONO = MONO,
    )
}

fn render_social_card_svg() -> String {
    let p = DARK;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" width="1280" height="640" role="img" aria-label="paperproof v0.2.0 social card">
  <defs>
    <linearGradient id="sc-bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{bg}"/>
      <stop offset="55%" stop-color="{bg_alt}"/>
      <stop offset="100%" stop-color="#0b1324"/>
    </linearGradient>
    <linearGradient id="sc-accent" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="{sky}"/>
      <stop offset="50%" stop-color="{emerald}"/>
      <stop offset="100%" stop-color="{amber}"/>
    </linearGradient>
    <pattern id="sc-grid" width="28" height="28" patternUnits="userSpaceOnUse">
      <circle cx="2" cy="2" r="1.2" fill="{muted}" fill-opacity="{grid_opacity}"/>
    </pattern>
  </defs>
  <rect x="0" y="0" width="1280" height="640" fill="url(#sc-bg)"/>
  <rect x="0" y="0" width="1280" height="640" fill="url(#sc-grid)"/>
  <rect x="28" y="28" width="1224" height="584" rx="28" fill="none" stroke="{border}" stroke-width="2"/>
  <path d="M 60 29 L 1220 29" stroke="url(#sc-accent)" stroke-width="4" stroke-linecap="round"/>

  <text x="80" y="106" font-family="{MONO}" font-size="16" font-weight="600" fill="{muted}">github.com/david-engelmann/paperproof</text>

  <!-- Left mark + title -->
  <rect x="80" y="138" width="76" height="76" rx="18" fill="{surface}" stroke="{sky}" stroke-width="2.2"/>
  <rect x="94" y="150" width="32" height="42" rx="4" fill="{surface_alt}" stroke="{sky}" stroke-width="1.8"/>
  <line x1="100" y1="160" x2="119" y2="160" stroke="{emerald}" stroke-width="2.5" stroke-linecap="round"/>
  <line x1="100" y1="169" x2="116" y2="169" stroke="{sky}" stroke-width="2.5" stroke-linecap="round"/>
  <line x1="100" y1="178" x2="111" y2="178" stroke="{red}" stroke-width="2.5" stroke-linecap="round"/>
  <circle cx="132" cy="188" r="12" fill="{emerald_bg}" stroke="{emerald}" stroke-width="2.2"/>
  <path d="M 127 188 L 130.5 191.5 L 137 184.5" fill="none" stroke="{emerald}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>

  <text x="178" y="196" font-family="{SANS}" font-size="62" font-weight="800" fill="{text}" letter-spacing="-1.5">paperproof</text>
  <rect x="524" y="152" width="102" height="36" rx="18" fill="{sky_bg}" stroke="{sky}" stroke-width="1.6"/>
  <text x="575" y="176" text-anchor="middle" font-family="{MONO}" font-size="17" font-weight="700" fill="{sky}">v0.2.0</text>

  <text x="80" y="272" font-family="{SANS}" font-size="30" font-weight="700" fill="{text}">Every claim an agent makes, checked on disk.</text>
  <text x="80" y="320" font-family="{SANS}" font-size="21" font-weight="500" fill="{muted}">Offline, zero-dep verifier for agent work reports and</text>
  <text x="80" y="350" font-family="{SANS}" font-size="21" font-weight="500" fill="{muted}">evidence bundles, emitting in-toto + SARIF verdicts.</text>

  <!-- Metric pills bottom left -->
  <rect x="80" y="408" width="152" height="50" rx="12" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1.5"/>
  <text x="156" y="439" text-anchor="middle" font-family="{MONO}" font-size="14" font-weight="700" fill="{emerald}">0 runtime deps</text>

  <rect x="246" y="408" width="214" height="50" rx="12" fill="{sky_bg}" stroke="{sky}" stroke-width="1.5"/>
  <text x="353" y="439" text-anchor="middle" font-family="{MONO}" font-size="14" font-weight="700" fill="{sky}">3,389 corpus claims</text>

  <rect x="474" y="408" width="204" height="50" rx="12" fill="{indigo_bg}" stroke="{indigo}" stroke-width="1.5"/>
  <text x="576" y="439" text-anchor="middle" font-family="{MONO}" font-size="14" font-weight="700" fill="{indigo}">72 live field runs</text>

  <rect x="80" y="476" width="598" height="48" rx="12" fill="{surface}" stroke="{border}" stroke-width="1.4"/>
  <text x="102" y="505" font-family="{MONO}" font-size="14" font-weight="600" fill="{text}">Exits fail-closed:</text>
  <text x="270" y="505" font-family="{MONO}" font-size="14" font-weight="700" fill="{emerald}">0 OK</text>
  <text x="336" y="505" font-family="{MONO}" font-size="14" font-weight="700" fill="{red}">1 CONTRADICTED</text>
  <text x="488" y="505" font-family="{MONO}" font-size="14" font-weight="700" fill="{amber}">2 / 3 GATED</text>

  <!-- Right preview terminal card -->
  <rect x="720" y="88" width="484" height="464" rx="20" fill="{surface}" stroke="{border}" stroke-width="2"/>
  <rect x="720" y="88" width="484" height="44" rx="20" fill="{surface_alt}"/>
  <rect x="720" y="114" width="484" height="18" fill="{surface_alt}"/>
  <circle cx="752" cy="110" r="6" fill="{red}"/>
  <circle cx="772" cy="110" r="6" fill="{amber}"/>
  <circle cx="792" cy="110" r="6" fill="{emerald}"/>
  <text x="818" y="115" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{muted}">paperproof verify examples/mixed</text>

  <text x="748" y="168" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{sky}">$ paperproof verify mixed/report.md \</text>
  <text x="766" y="190" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{sky}">    --bundle mixed/bundle</text>

  <rect x="744" y="214" width="436" height="34" rx="8" fill="{emerald_bg}"/>
  <text x="758" y="236" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{emerald}">line 6: OK exists</text>

  <rect x="744" y="256" width="436" height="34" rx="8" fill="{emerald_bg}"/>
  <text x="758" y="278" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{emerald}">line 7: OK span found verbatim</text>

  <rect x="744" y="298" width="436" height="40" rx="8" fill="{red_bg}" stroke="{red}" stroke-width="1.3"/>
  <text x="758" y="323" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{red}">line 8: CONTRADICTED says 3, disk 2</text>

  <rect x="744" y="346" width="436" height="34" rx="8" fill="{emerald_bg}"/>
  <text x="758" y="368" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{emerald}">line 9: OK sha256 matches</text>

  <rect x="744" y="388" width="436" height="36" rx="8" fill="{amber_bg}"/>
  <text x="758" y="411" font-family="{MONO}" font-size="13.5" font-weight="700" fill="{amber}">line 10: UNVERIFIABLE cited file missing</text>

  <line x1="744" y1="444" x2="1180" y2="444" stroke="{border}" stroke-width="1.2"/>
  <text x="748" y="472" font-family="{MONO}" font-size="14" font-weight="700" fill="{red}">claims checked: 5, not verified: 2, exit 1</text>
  <text x="748" y="502" font-family="{MONO}" font-size="11.5" fill="{muted}">INV-7: proves spans, hashes, counts, commits;</text>
  <text x="748" y="520" font-family="{MONO}" font-size="11.5" fill="{muted}">never claims semantic sentence entailment.</text>

  <text x="80" y="576" font-family="{MONO}" font-size="13.5" font-weight="600" fill="{muted}">pure Rust stdlib · no network · no report execution · MIT OR Apache-2.0</text>
</svg>"##,
        bg = p.bg,
        bg_alt = p.bg_alt,
        surface = p.surface,
        surface_alt = p.surface_alt,
        border = p.border,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        sky_bg = p.sky_bg,
        emerald = p.emerald,
        emerald_bg = p.emerald_bg,
        amber = p.amber,
        amber_bg = p.amber_bg,
        red = p.red,
        red_bg = p.red_bg,
        indigo = p.indigo,
        indigo_bg = p.indigo_bg,
        grid_opacity = p.grid_opacity,
        SANS = SANS,
        MONO = MONO,
    )
}

fn render_hero_svg(p: Palette, id_suffix: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360" role="img" aria-label="paperproof deterministic verification overview">
  <defs>
    <linearGradient id="hr-bg-{id_suffix}" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{bg}"/>
      <stop offset="100%" stop-color="{bg_alt}"/>
    </linearGradient>
    <linearGradient id="hr-bar-{id_suffix}" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="{sky}"/>
      <stop offset="50%" stop-color="{emerald}"/>
      <stop offset="100%" stop-color="{red}"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="1184" height="344" rx="22" fill="url(#hr-bg-{id_suffix})" stroke="{border}" stroke-width="1.8"/>
  <path d="M 38 9 L 1162 9" stroke="url(#hr-bar-{id_suffix})" stroke-width="3.5" stroke-linecap="round"/>

  <!-- Left column: pipeline inputs -> deterministic core -> exit codes -->
  <text x="44" y="46" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{sky}">DETERMINISTIC OFFLINE REPORT VERIFICATION</text>
  <text x="44" y="80" font-family="{SANS}" font-size="25" font-weight="800" fill="{text}">Catch fabricated counts, stale hashes,</text>
  <text x="44" y="110" font-family="{SANS}" font-size="25" font-weight="800" fill="{text}">and phantom PR/CI claims before sign-off.</text>

  <!-- Input pills -->
  <rect x="44" y="138" width="270" height="72" rx="12" fill="{surface}" stroke="{border}" stroke-width="1.4"/>
  <text x="60" y="164" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{sky}">1. MARKDOWN REPORT</text>
  <text x="60" y="186" font-family="{MONO}" font-size="12" fill="{muted}">- CLAIM: ... [evidence: ...]</text>

  <rect x="332" y="138" width="276" height="72" rx="12" fill="{surface}" stroke="{border}" stroke-width="1.4"/>
  <text x="348" y="164" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{indigo}">2. CONTAINED BUNDLE</text>
  <text x="348" y="186" font-family="{MONO}" font-size="12" fill="{muted}">files, logs, records/*.json, repo/</text>

  <!-- Exit gate pills -->
  <rect x="44" y="230" width="132" height="58" rx="12" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1.5"/>
  <text x="110" y="255" text-anchor="middle" font-family="{MONO}" font-size="15" font-weight="800" fill="{emerald}">exit 0</text>
  <text x="110" y="275" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{text}">VERIFIED</text>

  <rect x="190" y="230" width="136" height="58" rx="12" fill="{red_bg}" stroke="{red}" stroke-width="1.5"/>
  <text x="258" y="255" text-anchor="middle" font-family="{MONO}" font-size="15" font-weight="800" fill="{red}">exit 1</text>
  <text x="258" y="275" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{text}">CONTRADICTED</text>

  <rect x="340" y="230" width="128" height="58" rx="12" fill="{amber_bg}" stroke="{amber}" stroke-width="1.5"/>
  <text x="404" y="255" text-anchor="middle" font-family="{MONO}" font-size="15" font-weight="800" fill="{amber}">exit 2</text>
  <text x="404" y="275" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{text}">MALFORMED</text>

  <rect x="482" y="230" width="126" height="58" rx="12" fill="{amber_bg}" stroke="{amber}" stroke-width="1.5"/>
  <text x="545" y="255" text-anchor="middle" font-family="{MONO}" font-size="15" font-weight="800" fill="{amber}">exit 3</text>
  <text x="545" y="275" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{text}">UNVERIFIABLE</text>

  <text x="44" y="320" font-family="{MONO}" font-size="12" font-weight="600" fill="{muted}">fail-closed precedence: 1 (contradicted) &gt; 3 (unverifiable) &gt; 2 (malformed)</text>

  <!-- Right live comparison dossier -->
  <rect x="646" y="42" width="514" height="278" rx="16" fill="{surface}" stroke="{border}" stroke-width="1.6"/>
  <rect x="646" y="42" width="514" height="38" rx="16" fill="{surface_alt}"/>
  <rect x="646" y="64" width="514" height="16" fill="{surface_alt}"/>
  <text x="668" y="66" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{text}">AGENT CLAIM vs DISK TRUTH</text>
  <rect x="1032" y="49" width="112" height="24" rx="12" fill="{sky_bg}" stroke="{sky}" stroke-width="1"/>
  <text x="1088" y="65" text-anchor="middle" font-family="{MONO}" font-size="11" font-weight="700" fill="{sky}">FAIL CLOSED</text>

  <text x="668" y="108" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{muted}">Report claims:</text>
  <rect x="668" y="118" width="470" height="44" rx="8" fill="{surface_alt}" stroke="{border}" stroke-width="1"/>
  <text x="682" y="145" font-family="{MONO}" font-size="12" fill="{text}">Line items [evidence: count "^- " in ledger.txt == 3]</text>

  <text x="668" y="186" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{muted}">Bundle truth on disk:</text>
  <rect x="668" y="196" width="470" height="44" rx="8" fill="{red_bg}" stroke="{red}" stroke-width="1.4"/>
  <text x="682" y="223" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{red}">line 8: CONTRADICTED report says 3, recomputed 2</text>

  <rect x="668" y="256" width="144" height="36" rx="9" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1.2"/>
  <text x="740" y="279" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{emerald}">in-toto DSSE v1</text>

  <rect x="824" y="256" width="144" height="36" rx="9" fill="{sky_bg}" stroke="{sky}" stroke-width="1.2"/>
  <text x="896" y="279" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{sky}">SARIF 2.1.0</text>

  <rect x="980" y="256" width="158" height="36" rx="9" fill="{indigo_bg}" stroke="{indigo}" stroke-width="1.2"/>
  <text x="1059" y="279" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{indigo}">MCP stdio + WASM</text>
</svg>"##,
        id_suffix = id_suffix,
        bg = p.bg,
        bg_alt = p.bg_alt,
        surface = p.surface,
        surface_alt = p.surface_alt,
        border = p.border,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        sky_bg = p.sky_bg,
        emerald = p.emerald,
        emerald_bg = p.emerald_bg,
        amber = p.amber,
        amber_bg = p.amber_bg,
        red = p.red,
        red_bg = p.red_bg,
        indigo = p.indigo,
        indigo_bg = p.indigo_bg,
        SANS = SANS,
        MONO = MONO,
    )
}

fn render_how_it_works_svg(p: Palette, id_suffix: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 280" width="1080" height="280" role="img" aria-label="how paperproof works">
  <defs>
    <marker id="hw-arr-{id_suffix}" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="{sky}"/>
    </marker>
  </defs>
  <rect x="8" y="8" width="1064" height="264" rx="20" fill="{bg}" stroke="{border}" stroke-width="1.8"/>
  <text x="36" y="46" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{sky}">VERIFY AND EXTRACT PIPELINE · PURE RUST STDLIB · NO NETWORK</text>

  <!-- Step 1 -->
  <rect x="34" y="68" width="224" height="170" rx="14" fill="{surface}" stroke="{sky}" stroke-width="1.6"/>
  <text x="50" y="96" font-family="{MONO}" font-size="12" font-weight="700" fill="{sky}">1. INPUTS</text>
  <text x="50" y="124" font-family="{SANS}" font-size="17" font-weight="800" fill="{text}">Report + Bundle</text>
  <text x="50" y="152" font-family="{MONO}" font-size="12" fill="{muted}">- CLAIM: [evidence: ...]</text>
  <text x="50" y="174" font-family="{MONO}" font-size="12" fill="{muted}">or plain prose extract</text>
  <text x="50" y="196" font-family="{MONO}" font-size="12" fill="{muted}">files, logs, records, git</text>
  <text x="50" y="220" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{sky}">INV-1: zero execution</text>

  <line x1="258" y1="153" x2="290" y2="153" stroke="{sky}" stroke-width="2.5" marker-end="url(#hw-arr-{id_suffix})"/>

  <!-- Step 2 -->
  <rect x="296" y="68" width="224" height="170" rx="14" fill="{surface}" stroke="{indigo}" stroke-width="1.6"/>
  <text x="312" y="96" font-family="{MONO}" font-size="12" font-weight="700" fill="{indigo}">2. CONTAINMENT</text>
  <text x="312" y="124" font-family="{SANS}" font-size="17" font-weight="800" fill="{text}">Bundle Boundary</text>
  <text x="312" y="152" font-family="{MONO}" font-size="12" fill="{muted}">reject .. and / paths</text>
  <text x="312" y="174" font-family="{MONO}" font-size="12" fill="{muted}">reject symlinks and NUL</text>
  <text x="312" y="196" font-family="{MONO}" font-size="12" fill="{muted}">hex-validated git refs</text>
  <text x="312" y="220" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{indigo}">INV-5: sealed reads</text>

  <line x1="520" y1="153" x2="552" y2="153" stroke="{sky}" stroke-width="2.5" marker-end="url(#hw-arr-{id_suffix})"/>

  <!-- Step 3 -->
  <rect x="558" y="68" width="224" height="170" rx="14" fill="{surface}" stroke="{amber}" stroke-width="1.6"/>
  <text x="574" y="96" font-family="{MONO}" font-size="12" font-weight="700" fill="{amber}">3. RECOMPUTE</text>
  <text x="574" y="124" font-family="{SANS}" font-size="17" font-weight="800" fill="{text}">Check Every Fact</text>
  <text x="574" y="152" font-family="{MONO}" font-size="12" fill="{muted}">exists, quote, line count</text>
  <text x="574" y="174" font-family="{MONO}" font-size="12" fill="{muted}">SHA-256, test log tally</text>
  <text x="574" y="196" font-family="{MONO}" font-size="12" fill="{muted}">PR/CI JSON, D17 trust gate</text>
  <text x="574" y="220" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{amber}">INV-4: deterministic</text>

  <line x1="782" y1="153" x2="814" y2="153" stroke="{sky}" stroke-width="2.5" marker-end="url(#hw-arr-{id_suffix})"/>

  <!-- Step 4 -->
  <rect x="820" y="68" width="226" height="170" rx="14" fill="{surface}" stroke="{emerald}" stroke-width="1.6"/>
  <text x="836" y="96" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">4. FAIL CLOSED</text>
  <text x="836" y="124" font-family="{SANS}" font-size="17" font-weight="800" fill="{text}">Verdict &amp; Attest</text>
  <text x="836" y="152" font-family="{MONO}" font-size="12" fill="{muted}">D5 exits: 0, 1, 2, or 3</text>
  <text x="836" y="174" font-family="{MONO}" font-size="12" fill="{muted}">text, JSON, SARIF, GitHub</text>
  <text x="836" y="196" font-family="{MONO}" font-size="12" fill="{muted}">in-toto Statement + DSSE</text>
  <text x="836" y="220" font-family="{MONO}" font-size="11.5" font-weight="700" fill="{emerald}">INV-7: limit line kept</text>
</svg>"##,
        id_suffix = id_suffix,
        bg = p.bg,
        surface = p.surface,
        border = p.border,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        emerald = p.emerald,
        amber = p.amber,
        indigo = p.indigo,
        SANS = SANS,
        MONO = MONO,
    )
}

fn render_empirical_precision_svg(p: Palette) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 320" width="1080" height="320" role="img" aria-label="empirical false positive precision across 4 frozen corpora">
  <rect x="8" y="8" width="1064" height="304" rx="20" fill="{bg}" stroke="{border}" stroke-width="1.8"/>
  <text x="36" y="44" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{sky}">EMPIRICAL CORPUS MEASUREMENTS · 4 FROZEN CORPORA (v0-v3): 107 REPORTS, 3,389 ADJUDICATED CLAIMS</text>

  <!-- Left panel: Trusted extract classes <= 2% FPR -->
  <rect x="34" y="64" width="542" height="196" rx="14" fill="{surface}" stroke="{emerald}" stroke-width="1.5"/>
  <text x="54" y="92" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">TRUSTED EXTRACTION CLASSES (&lt;= 2.0% FPR · GATES EXIT CODE)</text>

  <!-- Bars -->
  <text x="54" y="124" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{text}">pr explicit</text>
  <rect x="190" y="111" width="220" height="16" rx="5" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1"/>
  <rect x="190" y="111" width="6" height="16" rx="3" fill="{emerald}"/>
  <text x="424" y="124" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">0.0% (0/160 v0-v3)</text>

  <text x="54" y="154" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{text}">gitsha / sha256</text>
  <rect x="190" y="141" width="220" height="16" rx="5" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1"/>
  <rect x="190" y="141" width="6" height="16" rx="3" fill="{emerald}"/>
  <text x="424" y="154" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">0.0% (0/160 v0-v3)</text>

  <text x="54" y="184" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{text}">tally (test pass)</text>
  <rect x="190" y="171" width="220" height="16" rx="5" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1"/>
  <rect x="190" y="171" width="8" height="16" rx="3" fill="{emerald}"/>
  <text x="424" y="184" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">0.0% v3 · 0.3% v2</text>

  <text x="54" y="214" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{text}">commit (short)</text>
  <rect x="190" y="201" width="220" height="16" rx="5" fill="{emerald_bg}" stroke="{emerald}" stroke-width="1"/>
  <rect x="190" y="201" width="10" height="16" rx="3" fill="{emerald}"/>
  <text x="424" y="214" font-family="{MONO}" font-size="12" font-weight="700" fill="{emerald}">0.0% v3 · 0.6% v2</text>

  <text x="54" y="242" font-family="{MONO}" font-size="11.5" fill="{muted}">Trusted classes trigger exit 1/3 just like `[evidence: ...]` markers.</text>

  <!-- Right panel: Provisional vs Rejected -->
  <rect x="596" y="64" width="450" height="196" rx="14" fill="{surface}" stroke="{amber}" stroke-width="1.5"/>
  <text x="616" y="92" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{amber}">PROVISIONAL &amp; REJECTED CLASSES (NEVER FAIL A RUN ALONE)</text>

  <rect x="616" y="110" width="410" height="40" rx="8" fill="{amber_bg}" stroke="{amber}" stroke-width="1"/>
  <text x="630" y="135" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{amber}">count: 2.6% v3 (4/153) -&gt; printed provisional</text>

  <rect x="616" y="158" width="410" height="40" rx="8" fill="{amber_bg}" stroke="{amber}" stroke-width="1"/>
  <text x="630" y="183" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{amber}">pr bare: 26.1% v3 (issue # vs PR #) -&gt; provisional</text>

  <rect x="616" y="206" width="410" height="40" rx="8" fill="{red_bg}" stroke="{red}" stroke-width="1"/>
  <text x="630" y="231" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{red}">size (12.9-36.7%) &amp; quote (69.6%) -&gt; dropped</text>

  <!-- Bottom field run strip -->
  <rect x="34" y="270" width="1012" height="28" rx="8" fill="{sky_bg}" stroke="{sky}" stroke-width="1"/>
  <text x="540" y="289" text-anchor="middle" font-family="{MONO}" font-size="12" font-weight="700" fill="{sky}">PLUS 72 LIVE FLEET FIELD RUNS: OVER 1,335 CLAIMS EXTRACTED ACROSS REAL AGENT REPORTS, 0 CONTRADICTED</text>
</svg>"##,
        bg = p.bg,
        surface = p.surface,
        border = p.border,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        sky_bg = p.sky_bg,
        emerald = p.emerald,
        emerald_bg = p.emerald_bg,
        amber = p.amber,
        amber_bg = p.amber_bg,
        red = p.red,
        red_bg = p.red_bg,
        MONO = MONO,
    )
}

fn render_semantic_boundary_svg(p: Palette) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 280" width="1080" height="280" role="img" aria-label="paperproof semantic boundary INV-7">
  <rect x="8" y="8" width="1064" height="264" rx="20" fill="{bg}" stroke="{border}" stroke-width="1.8"/>
  <text x="36" y="44" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{sky}">INV-7 · SEMANTIC BOUNDARY (EXACT PROOF SURFACE vs EXPLICIT NON-CLAIMS)</text>

  <!-- Left: What it proves -->
  <rect x="34" y="60" width="490" height="148" rx="14" fill="{surface}" stroke="{emerald}" stroke-width="1.6"/>
  <text x="54" y="88" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{emerald}">WHAT PAPERPROOF PROVES ON DISK</text>
  <text x="54" y="114" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">1. Cited path exists inside bundle (no escape, no symlink)</text>
  <text x="54" y="138" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">2. Exact quote span appears verbatim and SHA-256 matches</text>
  <text x="54" y="162" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">3. Literal/prefix line count and last test log tally recompute</text>
  <text x="54" y="186" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">4. Bundled records/*.json and git commit/tree hashes resolve</text>

  <!-- Center seam -->
  <line x1="540" y1="64" x2="540" y2="204" stroke="{border}" stroke-width="2" stroke-dasharray="5 5"/>

  <!-- Right: What it refuses -->
  <rect x="556" y="60" width="490" height="148" rx="14" fill="{surface}" stroke="{red}" stroke-width="1.6"/>
  <text x="576" y="88" font-family="{MONO}" font-size="12.5" font-weight="700" fill="{red}">WHAT PAPERPROOF REFUSES TO CLAIM</text>
  <text x="576" y="114" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">1. Whether a quoted span supports the sentence around it</text>
  <text x="576" y="138" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">2. Whether passing tests actually exercised the claimed fix</text>
  <text x="576" y="162" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">3. Whether upstream CI/host JSON records are trustworthy</text>
  <text x="576" y="186" font-family="{SANS}" font-size="14" font-weight="600" fill="{text}">4. Unmarked or silent claims that extract leaves untouched</text>

  <!-- Footer INV-7 pill -->
  <rect x="34" y="216" width="1012" height="44" rx="10" fill="{surface_alt}" stroke="{border}" stroke-width="1.2"/>
  <text x="540" y="234" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{muted}">Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve.</text>
  <text x="540" y="252" text-anchor="middle" font-family="{MONO}" font-size="11.5" font-weight="600" fill="{muted}">It does not prove a span supports the sentence it is attached to.</text>
</svg>"##,
        bg = p.bg,
        surface = p.surface,
        surface_alt = p.surface_alt,
        border = p.border,
        text = p.text,
        muted = p.muted,
        sky = p.sky,
        emerald = p.emerald,
        red = p.red,
        SANS = SANS,
        MONO = MONO,
    )
}

fn generate_svgs() -> Vec<SvgAsset> {
    let hero_dark = render_hero_svg(DARK, "dark");
    vec![
        SvgAsset {
            rel_path: "docs/media/icon.svg",
            content: render_icon_svg(),
        },
        SvgAsset {
            rel_path: "docs/media/paperproof-lockup-dark.svg",
            content: render_lockup_svg(DARK, "dark"),
        },
        SvgAsset {
            rel_path: "docs/media/paperproof-lockup-light.svg",
            content: render_lockup_svg(LIGHT, "light"),
        },
        SvgAsset {
            rel_path: "docs/assets/social-card.svg",
            content: render_social_card_svg(),
        },
        SvgAsset {
            rel_path: "docs/assets/hero.svg",
            content: hero_dark.clone(),
        },
        SvgAsset {
            rel_path: "docs/assets/hero-dark.svg",
            content: hero_dark,
        },
        SvgAsset {
            rel_path: "docs/assets/hero-light.svg",
            content: render_hero_svg(LIGHT, "light"),
        },
        SvgAsset {
            rel_path: "docs/media/how-it-works-dark.svg",
            content: render_how_it_works_svg(DARK, "dark"),
        },
        SvgAsset {
            rel_path: "docs/media/how-it-works-light.svg",
            content: render_how_it_works_svg(LIGHT, "light"),
        },
        SvgAsset {
            rel_path: "docs/media/empirical-precision-dark.svg",
            content: render_empirical_precision_svg(DARK),
        },
        SvgAsset {
            rel_path: "docs/media/empirical-precision-light.svg",
            content: render_empirical_precision_svg(LIGHT),
        },
        SvgAsset {
            rel_path: "docs/media/semantic-boundary-dark.svg",
            content: render_semantic_boundary_svg(DARK),
        },
        SvgAsset {
            rel_path: "docs/media/semantic-boundary-light.svg",
            content: render_semantic_boundary_svg(LIGHT),
        },
    ]
}

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn chrome_path() -> PathBuf {
    PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
}

fn find_ffmpeg() -> PathBuf {
    for candidate in [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "ffmpeg",
    ] {
        let p = Path::new(candidate);
        if p.is_absolute() && p.exists() {
            return p.to_path_buf();
        }
    }
    PathBuf::from("ffmpeg")
}

fn find_paperproof_binary(root: &Path) -> Option<PathBuf> {
    for rel in ["target/release/paperproof", "target/debug/paperproof"] {
        let p = root.join(rel);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn run_paperproof(
    bin: &Path,
    root: &Path,
    args: &[&str],
    expected_exit: i32,
) -> Result<String, String> {
    let out = Command::new(bin)
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {}: {e}", bin.display()))?;
    let actual_exit = out.status.code().unwrap_or(-1);
    if actual_exit != expected_exit {
        return Err(format!(
            "command `paperproof {}` exited {actual_exit}, expected {expected_exit}",
            args.join(" ")
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if stdout.trim().is_empty() && !stderr.trim().is_empty() {
        Ok(stderr.trim_end().to_string())
    } else {
        Ok(stdout.trim_end().to_string())
    }
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn colorize_line(line: &str) -> String {
    let esc = html_escape(line);
    if line.contains("CONTRADICTED") || line.contains("exit 1") {
        format!(r#"<span class="red">{esc}</span>"#)
    } else if line.contains("UNVERIFIABLE")
        || line.contains("exit 3")
        || line.contains("provisional")
    {
        format!(r#"<span class="amber">{esc}</span>"#)
    } else if line.contains(" OK ") || line.ends_with(" OK") || line.contains("exit 0") {
        format!(r#"<span class="emerald">{esc}</span>"#)
    } else if line.starts_with("Note:") {
        format!(r#"<span class="dim">{esc}</span>"#)
    } else if line.trim_start().starts_with('"') {
        format!(r#"<span class="sky">{esc}</span>"#)
    } else {
        esc
    }
}

fn truncate_middle_lines(output: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = output.lines().collect();
    if lines.len() <= max_lines {
        return output.to_string();
    }
    let head = &lines[..max_lines.saturating_sub(4)];
    let tail = &lines[lines.len().saturating_sub(3)..];
    let mut out = head.join("\n");
    out.push_str(&format!(
        "\n... ({} more payload lines omitted in terminal frame) ...\n",
        lines.len() - head.len() - tail.len()
    ));
    out.push_str(&tail.join("\n"));
    out
}

fn build_terminal_frame_html(
    step_badge: &str,
    title: &str,
    command: &str,
    output: &str,
    footer: &str,
    badge_tone: &str,
) -> String {
    let trimmed = truncate_middle_lines(output, 16);
    let mut body = format!(r#"<span class="cmd">$ {}</span>"#, html_escape(command));
    body.push('\n');
    for line in trimmed.lines() {
        body.push_str(&colorize_line(line));
        body.push('\n');
    }
    let (badge_color, badge_bg) = match badge_tone {
        "red" => ("#ef4444", "#361118"),
        "amber" => ("#f59e0b", "#312008"),
        "emerald" => ("#10b981", "#0a2a22"),
        _ => ("#38bdf8", "#0c253a"),
    };
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    width: 1120px; height: 620px;
    background: linear-gradient(135deg, #090e1a 0%, #0f172a 100%);
    font-family: ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    display: flex; align-items: center; justify-content: center; padding: 28px;
    color: #e2e8f0;
  }}
  .win {{
    width: 100%; height: 100%;
    background: #0d1424; border: 1.5px solid #293548; border-radius: 16px;
    display: flex; flex-direction: column; overflow: hidden;
    box-shadow: 0 24px 60px rgba(0,0,0,0.48);
  }}
  .bar {{
    height: 46px; background: #131d31; border-bottom: 1px solid #243247;
    display: flex; align-items: center; justify-content: space-between; padding: 0 18px;
  }}
  .dots {{ display: flex; gap: 8px; align-items: center; }}
  .dot {{ width: 12px; height: 12px; border-radius: 50%; }}
  .r {{ background: #ef4444; }} .y {{ background: #f59e0b; }} .g {{ background: #10b981; }}
  .title {{ font-size: 13px; color: #94a3b8; font-weight: 600; }}
  .badge {{
    font-family: ui-monospace, monospace; font-size: 12px; font-weight: 700;
    color: {badge_color}; background: {badge_bg}; border: 1px solid {badge_color};
    padding: 3px 11px; border-radius: 999px;
  }}
  pre {{
    flex: 1; padding: 22px 26px; overflow: hidden;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 14.5px; line-height: 1.54; white-space: pre-wrap; word-break: break-word;
  }}
  .cmd {{ color: #38bdf8; font-weight: 700; }}
  .sky {{ color: #7dd3fc; }}
  .emerald {{ color: #34d399; font-weight: 600; }}
  .amber {{ color: #fbbf24; font-weight: 600; }}
  .red {{ color: #f87171; font-weight: 700; }}
  .dim {{ color: #94a3b8; }}
  .foot {{
    height: 40px; background: #101829; border-top: 1px solid #243247;
    display: flex; align-items: center; justify-content: space-between;
    padding: 0 22px; font-family: ui-monospace, monospace; font-size: 12.5px; color: #94a3b8;
  }}
  .foot strong {{ color: #10b981; }}
</style>
</head>
<body>
  <div class="win">
    <div class="bar">
      <div class="dots">
        <span class="dot r"></span><span class="dot y"></span><span class="dot g"></span>
        <span class="title" style="margin-left:10px;">{title}</span>
      </div>
      <span class="badge">{step_badge}</span>
    </div>
    <pre>{body}</pre>
    <div class="foot">
      <span><strong>paperproof v0.2.0</strong> · offline binary capture</span>
      <span>{footer}</span>
    </div>
  </div>
</body>
</html>"##,
        title = html_escape(title),
        step_badge = html_escape(step_badge),
        body = body,
        footer = html_escape(footer),
        badge_color = badge_color,
        badge_bg = badge_bg,
    )
}

fn screenshot_url(
    chrome: &Path,
    profile_dir: &Path,
    url: &str,
    out_png: &Path,
    width: u32,
    height: u32,
    transparent: bool,
) -> Result<(), String> {
    for attempt in 0..2 {
        let _ = fs::remove_file(out_png);
        let mut cmd = Command::new(chrome);
        cmd.args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            &format!("--user-data-dir={}", profile_dir.display()),
            &format!("--window-size={width},{height}"),
            &format!("--screenshot={}", out_png.display()),
        ]);
        if transparent {
            cmd.arg("--default-background-color=00000000");
        }
        cmd.arg(url);
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run headless Chrome: {e}"))?;
        if status.success()
            || (attempt == 1 && out_png.metadata().map(|m| m.len() > 0).unwrap_or(false))
        {
            return Ok(());
        }
    }
    Err(format!("headless Chrome failed for {url}"))
}

fn render_rasters(root: &Path) -> Result<(), String> {
    let chrome = chrome_path();
    if !chrome.exists() {
        return Err(format!("Chrome not found at {}", chrome.display()));
    }
    let ffmpeg = find_ffmpeg();
    let bin = find_paperproof_binary(root).ok_or_else(|| {
        "built paperproof binary not found in target/release or target/debug; run cargo build first"
            .to_string()
    })?;

    let work_dir = root.join("tools/render_assets/target/frames");
    let profile_dir = root.join("tools/render_assets/target/chrome-profile");
    fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

    let icon_svg = root.join("docs/media/icon.svg");
    let icon_png = root.join("docs/media/icon.png");
    screenshot_url(
        &chrome,
        &profile_dir,
        &format!("file://{}", icon_svg.display()),
        &icon_png,
        256,
        256,
        true,
    )?;

    let sc_svg = root.join("docs/assets/social-card.svg");
    let sc_png = root.join("docs/assets/social-card.png");
    screenshot_url(
        &chrome,
        &profile_dir,
        &format!("file://{}", sc_svg.display()),
        &sc_png,
        1280,
        640,
        false,
    )?;
    fs::copy(&sc_png, root.join("docs/media/social-card-dark.png"))
        .map_err(|e| format!("failed copying social-card-dark.png: {e}"))?;

    for (svg_rel, png_name, w, h) in [
        (
            "docs/media/paperproof-lockup-dark.svg",
            "preview-lockup-dark.png",
            560u32,
            96u32,
        ),
        (
            "docs/assets/hero-dark.svg",
            "preview-hero-dark.png",
            1200,
            360,
        ),
        (
            "docs/media/how-it-works-dark.svg",
            "preview-how-it-works-dark.png",
            1080,
            280,
        ),
        (
            "docs/media/empirical-precision-dark.svg",
            "preview-empirical-precision-dark.png",
            1080,
            320,
        ),
        (
            "docs/media/semantic-boundary-dark.svg",
            "preview-semantic-boundary-dark.png",
            1080,
            280,
        ),
    ] {
        screenshot_url(
            &chrome,
            &profile_dir,
            &format!("file://{}", root.join(svg_rel).display()),
            &work_dir.join(png_name),
            w,
            h,
            false,
        )?;
    }

    struct Scene<'a> {
        badge: &'a str,
        tone: &'a str,
        title: &'a str,
        args: &'a [&'a str],
        expected_exit: i32,
        footer: &'a str,
    }

    let scenes = [
        Scene {
            badge: "SCENE 1 · CONTRADICTED (EXIT 1)",
            tone: "red",
            title: "paperproof verify · catches wrong count + missing receipt",
            args: &[
                "verify",
                "examples/mixed/report.md",
                "--bundle",
                "examples/mixed/bundle",
            ],
            expected_exit: 1,
            footer: "fails closed on recomputed count mismatch",
        },
        Scene {
            badge: "SCENE 2 · RECORDS VERIFIED (EXIT 0)",
            tone: "emerald",
            title: "paperproof verify · test logs + host JSON records",
            args: &[
                "verify",
                "examples/records/report.md",
                "--bundle",
                "examples/records/bundle",
            ],
            expected_exit: 0,
            footer: "offline records/pr-41.json + ci-*.json check",
        },
        Scene {
            badge: "SCENE 3 · UNMARKED PROSE (EXIT 3)",
            tone: "amber",
            title: "paperproof extract · unmarked agent prose gate",
            args: &[
                "extract",
                "examples/unmarked/report.md",
                "--bundle",
                "examples/records/bundle",
            ],
            expected_exit: 3,
            footer: "trusted classes gate exit code; missing evidence fails closed",
        },
        Scene {
            badge: "SCENE 4 · ATTESTATION STATEMENT (EXIT 0)",
            tone: "sky",
            title: "paperproof verify --attest · in-toto v1 Statement",
            args: &[
                "verify",
                "examples/quickstart/report.md",
                "--bundle",
                "examples/quickstart/bundle",
                "--attest",
            ],
            expected_exit: 0,
            footer: "deterministic Statement + D22 predicateType + INV-7 limit",
        },
    ];

    for (idx, scene) in scenes.iter().enumerate() {
        let output = run_paperproof(&bin, root, scene.args, scene.expected_exit)?;
        let cmd_str = format!("paperproof {}", scene.args.join(" "));
        let html = build_terminal_frame_html(
            scene.badge,
            scene.title,
            &cmd_str,
            &output,
            scene.footer,
            scene.tone,
        );
        let html_path = work_dir.join(format!("frame_{idx:02}.html"));
        let png_path = work_dir.join(format!("frame_{idx:02}.png"));
        fs::write(&html_path, html).map_err(|e| e.to_string())?;
        screenshot_url(
            &chrome,
            &profile_dir,
            &format!("file://{}", html_path.display()),
            &png_path,
            1120,
            620,
            false,
        )?;
    }

    fs::copy(
        work_dir.join("frame_00.png"),
        root.join("docs/media/demo-poster.png"),
    )
    .map_err(|e| format!("failed writing demo-poster.png: {e}"))?;

    let palette_path = work_dir.join("palette.png");
    let demo_gif = root.join("docs/media/demo.gif");
    let pal_status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-framerate",
            "0.40",
            "-i",
            &work_dir.join("frame_%02d.png").to_string_lossy(),
            "-vf",
            "scale=960:-1:flags=lanczos,palettegen=stats_mode=diff",
            &palette_path.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("failed to run ffmpeg palettegen: {e}"))?;
    if !pal_status.success() {
        return Err("ffmpeg palettegen failed".to_string());
    }
    let gif_status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-framerate",
            "0.40",
            "-i",
            &work_dir.join("frame_%02d.png").to_string_lossy(),
            "-i",
            &palette_path.to_string_lossy(),
            "-lavfi",
            "scale=960:-1:flags=lanczos [x]; [x][1:v] paletteuse=dither=bayer:bayer_scale=3",
            "-loop",
            "0",
            &demo_gif.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("failed to run ffmpeg paletteuse: {e}"))?;
    if !gif_status.success() {
        return Err("ffmpeg gif encode failed".to_string());
    }

    let size = fs::metadata(&demo_gif).map_err(|e| e.to_string())?.len();
    if size > 2_500_000 {
        return Err(format!("demo.gif exceeded 2.5 MB ({size} bytes)"));
    }
    println!(
        "Rendered PNGs and demo.gif ({:.1} KiB) successfully.",
        size as f64 / 1024.0
    );
    Ok(())
}

fn check_assets(root: &Path, svgs: &[SvgAsset]) -> Result<(), String> {
    for asset in svgs {
        let p = root.join(asset.rel_path);
        let on_disk = fs::read_to_string(&p)
            .map_err(|e| format!("missing generated asset {}: {e}", asset.rel_path))?;
        if on_disk != asset.content {
            return Err(format!(
                "generated asset {} differs from tools/render_assets output",
                asset.rel_path
            ));
        }
    }
    for rel in [
        "docs/assets/social-card.png",
        "docs/media/social-card-dark.png",
        "docs/media/icon.png",
        "docs/media/demo-poster.png",
        "docs/media/demo.gif",
    ] {
        let meta =
            fs::metadata(root.join(rel)).map_err(|e| format!("missing raster asset {rel}: {e}"))?;
        if meta.len() == 0 {
            return Err(format!("raster asset {rel} is empty"));
        }
    }
    let gif_len = fs::metadata(root.join("docs/media/demo.gif"))
        .map_err(|e| e.to_string())?
        .len();
    if gif_len > 2_500_000 {
        return Err(format!(
            "docs/media/demo.gif exceeds 2.5 MB ({gif_len} bytes)"
        ));
    }
    let sc1 = fs::read(root.join("docs/assets/social-card.png")).map_err(|e| e.to_string())?;
    let sc2 = fs::read(root.join("docs/media/social-card-dark.png")).map_err(|e| e.to_string())?;
    if sc1 != sc2 {
        return Err(
            "docs/media/social-card-dark.png must match docs/assets/social-card.png".to_string(),
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let check_only = args.iter().any(|a| a == "--check");
    let root = repo_root();
    let svgs = generate_svgs();

    if check_only {
        match check_assets(&root, &svgs) {
            Ok(()) => {
                println!(
                    "Verified {} SVGs and 5 raster assets under docs/.",
                    svgs.len()
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("asset check failed: {err}");
                return ExitCode::from(2);
            }
        }
    }

    for asset in &svgs {
        let p = root.join(asset.rel_path);
        if let Some(parent) = p.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            eprintln!("mkdir failed: {e}");
            return ExitCode::from(2);
        }
        if let Err(e) = fs::write(&p, asset.content.as_bytes()) {
            eprintln!("write {} failed: {e}", asset.rel_path);
            return ExitCode::from(2);
        }
    }

    if let Err(err) = render_rasters(&root) {
        eprintln!("raster render failed: {err}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
