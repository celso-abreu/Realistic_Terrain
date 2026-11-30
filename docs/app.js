(() => {
  "use strict";

  const REPO = "celso-abreu/Realistic_Terrain";
  const CACHE_KEY = "rt_gh_releases_v1";
  const CACHE_TTL_MS = 180_000;

  const I18N = {
    pt: {
      "top.status": "Native Multi-Thread · Sempre atualizado",
      "hero.subtitle":
        "Geração realista de terreno em Rust nativo multi-thread para o Horizon — continentes tectônicos, picos alpinos e rios contínuos.",
      "dl.cta": "Baixar",
      "install.heading": "Instalação (Native Mod)",
      "install.s1":
        "No Horizon Launcher, abra <code>Mods &gt; Add from GitHub</code> (ou use <code>Add native mod</code> com o <code>.hmod</code> baixado).",
      "install.s2":
        "Cole <code>https://github.com/celso-abreu/Realistic_Terrain</code> e marque <code>Trust native code</code>.",
      "install.s3":
        "Clique em <code>Native Build</code> na sua instância e crie um novo mundo!",
      "map.heading": "O terreno, pela seed",
      "map.body":
        "Região de 6144 &times; 6144 blocos com a seed <code>2026</code>, renderizada pelo próprio motor do mod: continentes tectônicos, cordilheiras alpinas e rios meandrantes escavando vales.",
      "foot.notes": "Notas da versão",
      "note.status":
        "O binário <code>.hmod</code> é publicado em GitHub Releases assim que o build do SDK fixado estiver disponível — os passos acima funcionam com o código do repositório."
    },
    en: {
      "top.status": "Native Multi-Thread · Always up to date",
      "hero.subtitle":
        "Multi-threaded native Rust world generation for Horizon — tectonic continents, jagged alpine peaks, and meandering river valleys.",
      "dl.cta": "Download",
      "install.heading": "Installation (Native Mod)",
      "install.s1":
        "In Horizon Launcher, open <code>Mods &gt; Add from GitHub</code> (or use <code>Add native mod</code> with the downloaded <code>.hmod</code>).",
      "install.s2":
        "Paste <code>https://github.com/celso-abreu/Realistic_Terrain</code> and enable <code>Trust native code</code>.",
      "install.s3":
        "Run <code>Native Build</code> on your instance and create a new world!",
      "map.heading": "The terrain, by seed",
      "map.body":
        "A 6144 &times; 6144 block region on seed <code>2026</code>, rendered by the mod's own engine: tectonic continents, alpine cordilleras and meandering rivers cutting valleys.",
      "foot.notes": "Release notes",
      "note.status":
        "The <code>.hmod</code> binary is published to GitHub Releases as soon as the pinned SDK build is available — the steps above work from the repository source."
    }
  };

  let currentLang = detectInitialLang();
  let cachedBuildInfo = null;
  let cachedReleases = [];

  function detectInitialLang() {
    try {
      const saved = localStorage.getItem("rt_lang");
      if (saved === "pt" || saved === "en") return saved;
    } catch (_) {}
    const nav = (navigator.language || "en").toLowerCase();
    return nav.startsWith("pt") ? "pt" : "en";
  }

  function formatBytes(bytes) {
    if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes <= 0) {
      return "Native .hmod";
    }
    if (bytes >= 1024 * 1024) {
      return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    }
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }

  function formatShortDate(iso) {
    if (!iso) return "main";
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return "main";
    return d.toLocaleDateString(currentLang === "pt" ? "pt-BR" : "en-US", {
      year: "numeric",
      month: "short",
      day: "2-digit"
    });
  }

  function parseSemver(tag) {
    const m = String(tag || "").match(/(\d+)\.(\d+)\.(\d+)/);
    return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : [0, 0, 0];
  }

  function compareSemver(a, b) {
    const pa = parseSemver(a);
    const pb = parseSemver(b);
    for (let i = 0; i < 3; i++) {
      if (pa[i] !== pb[i]) return pa[i] - pb[i];
    }
    return 0;
  }

  function findHmodAsset(release) {
    if (!release || !Array.isArray(release.assets)) return null;
    return (
      release.assets.find((a) => a.name === "realistic_terrain.hmod") ||
      release.assets.find((a) => String(a.name || "").endsWith(".hmod")) ||
      null
    );
  }

  async function fetchBuildInfo() {
    try {
      const res = await fetch("./build-info.json", { cache: "no-cache" });
      return res.ok ? await res.json() : null;
    } catch (_) {
      return null;
    }
  }

  async function fetchGitHubReleases() {
    try {
      const cachedRaw = sessionStorage.getItem(CACHE_KEY);
      if (cachedRaw) {
        const parsed = JSON.parse(cachedRaw);
        if (Date.now() - parsed.ts < CACHE_TTL_MS && Array.isArray(parsed.data)) {
          return parsed.data;
        }
      }
    } catch (_) {}

    try {
      const res = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=5`, {
        headers: { Accept: "application/vnd.github+json" }
      });
      if (!res.ok) return [];
      const data = await res.json();
      if (!Array.isArray(data)) return [];
      try {
        sessionStorage.setItem(CACHE_KEY, JSON.stringify({ ts: Date.now(), data }));
      } catch (_) {}
      return data;
    } catch (_) {
      return [];
    }
  }

  function renderDynamicState() {
    const info = cachedBuildInfo;
    const releases = cachedReleases;
    const latestRel = (releases || []).find((r) => !r.draft && findHmodAsset(r));
    const latestAsset = latestRel ? findHmodAsset(latestRel) : null;

    let chosenTag = (info && info.tag) || "v0.1.0";
    let chosenUrl =
      (info && info.release_tagged_url) ||
      `https://github.com/${REPO}/releases/latest/download/realistic_terrain.hmod`;
    let chosenFilename = (info && info.hmod_filename) || "realistic_terrain.hmod";
    let chosenSize = info ? info.hmod_size_bytes : null;
    let chosenDate = info ? info.built_at_utc : null;
    let releaseNotesUrl = `https://github.com/${REPO}/releases/tag/${chosenTag}`;

    if (info && info.has_bundled_hmod && info.bundled_download_url) {
      chosenUrl = info.bundled_download_url;
      if (latestRel && latestAsset && compareSemver(latestRel.tag_name, info.tag) > 0) {
        chosenTag = latestRel.tag_name;
        chosenUrl = latestAsset.browser_download_url;
        chosenFilename = latestAsset.name;
        chosenSize = latestAsset.size;
        chosenDate = latestRel.published_at;
        releaseNotesUrl = latestRel.html_url || releaseNotesUrl;
      }
    } else if (latestRel && latestAsset) {
      if (!info || compareSemver(latestRel.tag_name, info.tag) >= 0) {
        chosenTag = latestRel.tag_name;
        chosenUrl = latestAsset.browser_download_url;
        chosenFilename = latestAsset.name;
        chosenSize = latestAsset.size;
        chosenDate = latestRel.published_at;
        releaseNotesUrl = latestRel.html_url || releaseNotesUrl;
      } else {
        chosenUrl = info.release_latest_url;
      }
    } else {
      // Releases could not be read (offline, API limit, or none published yet).
      // Never leave a link to a file that may not exist: point at the releases
      // page and say so, so the install steps stay usable.
      chosenUrl = `https://github.com/${REPO}/releases`;
      releaseNotesUrl = chosenUrl;
    }

    const dlBtn = document.getElementById("primary-download-btn");
    const dlBadge = document.getElementById("dl-badge");
    const metaSize = document.getElementById("meta-size");
    const metaDate = document.getElementById("meta-date");
    const footVer = document.getElementById("foot-version");
    const relLink = document.getElementById("release-link");

    const hasBinary = Boolean(info && info.has_bundled_hmod) || Boolean(latestAsset);
    const buildNote = document.getElementById("build-note");
    if (buildNote) buildNote.hidden = hasBinary;

    if (dlBtn) {
      dlBtn.href = chosenUrl;
      dlBtn.setAttribute("download", chosenFilename);
    }
    if (dlBadge) dlBadge.textContent = chosenTag;
    if (metaSize) metaSize.textContent = formatBytes(chosenSize);
    if (metaDate) metaDate.textContent = chosenDate ? formatShortDate(chosenDate) : "main";
    if (footVer) footVer.textContent = chosenTag;
    if (relLink) relLink.href = releaseNotesUrl;
  }

  function applyTranslations() {
    document.documentElement.lang = currentLang === "pt" ? "pt-BR" : "en";
    const toggle = document.getElementById("lang-toggle");
    if (toggle) toggle.textContent = currentLang === "pt" ? "EN" : "PT";

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (key && I18N[currentLang][key]) {
        el.innerHTML = I18N[currentLang][key];
      }
    });

    renderDynamicState();
    renderMapStats();
  }

  function setupInteractions() {
    const langBtn = document.getElementById("lang-toggle");
    if (langBtn) {
      langBtn.addEventListener("click", () => {
        currentLang = currentLang === "pt" ? "en" : "pt";
        try {
          localStorage.setItem("rt_lang", currentLang);
        } catch (_) {}
        applyTranslations();
      });
    }
  }

  // Measured with `python3 tools/preview_terrain.py --seed 2026 --size 384 --step 16 --stats`.
  const MAP_STATS = {
    pt: "65% terra · 35% oceano · 1,5% acima de Y142 · 0,11% acima de Y178 · 1,9% rios",
    en: "65% land · 35% ocean · 1.5% above Y142 · 0.11% above Y178 · 1.9% rivers"
  };

  function renderMapStats() {
    const el = document.getElementById("map-stats");
    if (el) el.textContent = MAP_STATS[currentLang] || MAP_STATS.en;
  }

  async function init() {
    setupInteractions();
    applyTranslations();
    renderMapStats();
    const [info, releases] = await Promise.all([fetchBuildInfo(), fetchGitHubReleases()]);
    cachedBuildInfo = info;
    cachedReleases = releases;
    renderDynamicState();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
