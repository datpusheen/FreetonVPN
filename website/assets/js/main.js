/* ==========================================================================
   Freeton VPN v3.4.1 — Website Interactions & Multi-Platform Metadata Sync
   Vanilla ES2020+, zero dependencies, offline-safe fallback.
   ========================================================================== */

(function () {
  'use strict';

  const FALLBACK_SITE = {
    product: 'Freeton VPN',
    author: 'pishun',
    version: '3.4.1',
    release_date: '2026-12-26',
    license: 'GPL-3.0-or-later',
    release_url: 'https://github.com/datpusheen/FreetonVPN/releases/tag/v3.4.1',
    source_url: 'https://github.com/datpusheen/FreetonVPN',
    windows: {
      filename: 'FreetonVPN-Setup-x64.exe',
      size_bytes: 15805221,
      sha256: '1f235defa4bc0117560001c2b8d1aa8bd68823e392156c66c17c7f9fa1d64307',
      download_url: 'https://github.com/datpusheen/FreetonVPN/releases/download/v3.4.1/FreetonVPN-Setup-x64.exe',
      manifest_url: 'https://raw.githubusercontent.com/datpusheen/FreetonVPN/refs/heads/master/version-rust.json',
      os_requirement: 'Windows 10 / Windows 11 (64-bit)'
    },
    android: {
      filename: 'FreetonVPN-android-release.apk',
      version_code: 2,
      size_bytes: 66212960,
      sha256: 'e4a22d4cd858118ccab96b817b7e22200dcf4af342a2cb9f7a67d0fb8f8163e2',
      download_url: 'https://github.com/datpusheen/FreetonVPN/releases/download/v3.4.1/FreetonVPN-android-release.apk',
      manifest_url: 'https://raw.githubusercontent.com/datpusheen/FreetonVPN/refs/heads/master/version-android.json',
      os_requirement: 'Android 10+ (API 29+, arm64-v8a / armeabi-v7a)'
    }
  };

  const GITHUB_LATEST_API = 'https://api.github.com/repos/datpusheen/FreetonVPN/releases/latest';
  const WINDOWS_MANIFEST_URL = FALLBACK_SITE.windows.manifest_url;
  const ANDROID_MANIFEST_URL = FALLBACK_SITE.android.manifest_url;

  const PREVIEW_DATA = {
    warp: {
      title: 'WARP · Kết nối 1 chạm',
      subtitle: 'Không cần tài khoản · WireGuard tunnel đã sẵn sàng',
      badge: 'Miễn phí',
      nodes: [
        { name: 'Cloudflare Edge · Tự chọn gần nhất', meta: 'Anycast WireGuard · Không giới hạn băng thông', load: 'Tối ưu', loadClass: 'metric-good', ping: '19 ms', pingClass: 'metric-good' },
        { name: 'JP-FREE#42 · Tokyo (Proton Free)', meta: 'Game Mode · Ping thấp khu vực APAC', load: 'Tải 62%', loadClass: 'metric-warn', ping: '48 ms', pingClass: 'metric-good' },
        { name: 'NL-FREE#118 · Amsterdam', meta: 'Duyệt web & phát trực tuyến', load: 'Tải 86%', loadClass: 'metric-high', ping: '174 ms', pingClass: 'metric-warn' }
      ]
    },
    proton: {
      title: 'Proton VPN Free · Đã đăng nhập',
      subtitle: 'SRP 2FA · Danh mục node lọc theo ping & Game Mode',
      badge: 'Game Mode',
      nodes: [
        { name: 'SG-FREE#12 · Singapore', meta: 'PC & Mobile · Ưu tiên ping thấp', load: 'Tải 44%', loadClass: 'metric-good', ping: '31 ms', pingClass: 'metric-good' },
        { name: 'JP-FREE#42 · Tokyo', meta: 'Ổn định cho máy chủ game Đông Á', load: 'Tải 62%', loadClass: 'metric-warn', ping: '48 ms', pingClass: 'metric-good' },
        { name: 'US-FREE#88 · Los Angeles', meta: 'Duyệt web toàn cầu', load: 'Tải 82%', loadClass: 'metric-high', ping: '186 ms', pingClass: 'metric-warn' }
      ]
    }
  };

  const DownloadTabState = {
    activePlatform: /Android/i.test(navigator.userAgent || '') ? 'android' : 'windows',
    previewTheme: 'teal',
    previewMode: 'warp'
  };

  const checksumStore = {
    windows: '',
    android: ''
  };

  const prefersReducedMotion = () =>
    Boolean(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);

  function formatBytes(bytes) {
    const num = Number(bytes);
    if (!Number.isFinite(num) || num <= 0) return null;
    const mb = num / (1024 * 1024);
    return `${mb.toFixed(1)} MB (${num.toLocaleString('en-US')} bytes)`;
  }

  function showToast(message) {
    const container = document.getElementById('toastContainer');
    if (!container) return;
    container.textContent = '';
    const el = document.createElement('div');
    el.className = 'toast';
    el.textContent = message;
    container.appendChild(el);
    window.setTimeout(() => {
      if (el.parentNode === container) {
        container.removeChild(el);
      }
    }, 3000);
  }

  function escapeHtml(text) {
    return String(text || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  async function copyText(text, label) {
    if (!text) {
      showToast(`Chưa có mã SHA-256 cho ${label}.`);
      return;
    }
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(text);
      } else {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.setAttribute('readonly', '');
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
      }
      showToast(`Đã sao chép SHA-256 (${label}).`);
    } catch {
      showToast('Không thể sao chép tự động, vui lòng bôi đen mã để copy.');
    }
  }

  /* --------------------------------------------------------------------------
     Mobile Navigation Drawer
     -------------------------------------------------------------------------- */
  function initMobileNav() {
    const toggle = document.getElementById('mobileToggle');
    const drawer = document.getElementById('mobileDrawer');
    if (!toggle || !drawer) return;

    function setOpen(open) {
      toggle.setAttribute('aria-expanded', open ? 'true' : 'false');
      if (open) {
        drawer.removeAttribute('hidden');
        drawer.removeAttribute('inert');
      } else {
        drawer.setAttribute('hidden', '');
        drawer.setAttribute('inert', '');
      }
    }

    toggle.addEventListener('click', () => {
      const isOpen = toggle.getAttribute('aria-expanded') === 'true';
      setOpen(!isOpen);
    });

    drawer.querySelectorAll('a').forEach((link) => {
      link.addEventListener('click', () => setOpen(false));
    });

    document.addEventListener('click', (event) => {
      if (toggle.getAttribute('aria-expanded') !== 'true') return;
      if (!drawer.contains(event.target) && !toggle.contains(event.target)) {
        setOpen(false);
      }
    });

    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && toggle.getAttribute('aria-expanded') === 'true') {
        setOpen(false);
        toggle.focus();
      }
    });
  }

  /* --------------------------------------------------------------------------
     Accessible Platform Tabs (focusgroup fallback + hidden="until-found")
     -------------------------------------------------------------------------- */
  function initPlatformTabs() {
    const tablist = document.querySelector('[role="tablist"]');
    const tabs = Array.from(document.querySelectorAll('[data-platform-tab]'));
    const panels = Array.from(document.querySelectorAll('[data-platform-panel]'));
    if (!tablist || tabs.length === 0 || panels.length === 0) return;

    function activate(platform, moveFocus) {
      DownloadTabState.activePlatform = platform;
      tabs.forEach((tab) => {
        const selected = tab.getAttribute('data-platform-tab') === platform;
        tab.setAttribute('aria-selected', selected ? 'true' : 'false');
        tab.setAttribute('tabindex', selected ? '0' : '-1');
        if (selected && moveFocus) {
          tab.focus();
        }
      });
      panels.forEach((panel) => {
        const isTarget = panel.getAttribute('data-platform-panel') === platform;
        if (isTarget) {
          panel.removeAttribute('hidden');
          panel.setAttribute('tabindex', '0');
        } else {
          panel.setAttribute('hidden', 'until-found');
          panel.removeAttribute('tabindex');
        }
      });
    }

    tabs.forEach((tab) => {
      tab.addEventListener('click', () => {
        const platform = tab.getAttribute('data-platform-tab');
        if (platform) activate(platform, false);
      });
    });

    tablist.addEventListener('keydown', (event) => {
      const currentIndex = tabs.indexOf(document.activeElement);
      if (currentIndex === -1) return;
      let nextIndex = -1;
      if (event.key === 'ArrowRight') nextIndex = (currentIndex + 1) % tabs.length;
      else if (event.key === 'ArrowLeft') nextIndex = (currentIndex - 1 + tabs.length) % tabs.length;
      else if (event.key === 'Home') nextIndex = 0;
      else if (event.key === 'End') nextIndex = tabs.length - 1;
      if (nextIndex !== -1) {
        event.preventDefault();
        const target = tabs[nextIndex].getAttribute('data-platform-tab');
        if (target) activate(target, true);
      }
    });

    panels.forEach((panel) => {
      panel.addEventListener('beforematch', () => {
        const platform = panel.getAttribute('data-platform-panel');
        if (platform) activate(platform, false);
      });
    });

    activate(DownloadTabState.activePlatform, false);
  }

  /* --------------------------------------------------------------------------
     Hero App Preview (3 Themes + WARP / Proton Toggle)
     -------------------------------------------------------------------------- */
  function initHeroPreview() {
    const preview = document.getElementById('heroPreview');
    if (!preview) return;

    const swatchButtons = Array.from(preview.querySelectorAll('[data-theme-pick]'));
    const modeButtons = Array.from(preview.querySelectorAll('[data-preview-mode]'));
    const titleEl = document.getElementById('previewTitle');
    const subtitleEl = document.getElementById('previewSubtitle');
    const badgeEl = document.getElementById('previewBadge');
    const nodesEl = document.getElementById('previewNodes');

    function setTheme(theme) {
      if (!['teal', 'purple', 'oled'].includes(theme)) return;
      DownloadTabState.previewTheme = theme;
      preview.setAttribute('data-preview-theme', theme);
      swatchButtons.forEach((btn) => {
        btn.setAttribute('aria-pressed', btn.getAttribute('data-theme-pick') === theme ? 'true' : 'false');
      });
    }

    function setMode(mode) {
      const data = PREVIEW_DATA[mode];
      if (!data) return;
      DownloadTabState.previewMode = mode;
      modeButtons.forEach((btn) => {
        btn.setAttribute('aria-pressed', btn.getAttribute('data-preview-mode') === mode ? 'true' : 'false');
      });
      if (titleEl) titleEl.textContent = data.title;
      if (subtitleEl) subtitleEl.textContent = data.subtitle;
      if (badgeEl) badgeEl.textContent = data.badge;
      if (nodesEl) {
        nodesEl.innerHTML = data.nodes
          .map(
            (n) => `<div class="mockup-node">
              <div>
                <div class="mockup-node-name">${escapeHtml(n.name)}</div>
                <div class="mockup-node-meta">${escapeHtml(n.meta)}</div>
              </div>
              <span class="metric-chip ${n.loadClass} mockup-load">${escapeHtml(n.load)}</span>
              <span class="metric-chip ${n.pingClass}">${escapeHtml(n.ping)}</span>
            </div>`
          )
          .join('');
      }
    }

    swatchButtons.forEach((btn) => {
      btn.addEventListener('click', () => setTheme(btn.getAttribute('data-theme-pick')));
    });

    modeButtons.forEach((btn) => {
      btn.addEventListener('click', () => setMode(btn.getAttribute('data-preview-mode')));
    });
  }

  /* --------------------------------------------------------------------------
     Scroll Progress Fallback (only when CSS scroll-timeline unavailable)
     -------------------------------------------------------------------------- */
  function initScrollProgressFallback() {
    const bar = document.getElementById('scrollProgressBar');
    if (!bar) return;
    if (prefersReducedMotion()) return;
    if (window.CSS && CSS.supports && CSS.supports('animation-timeline', 'scroll()')) {
      return;
    }

    let ticking = false;
    function update() {
      const doc = document.documentElement;
      const maxScroll = Math.max(1, doc.scrollHeight - window.innerHeight);
      const ratio = Math.min(1, Math.max(0, window.scrollY / maxScroll));
      bar.style.transform = `scaleX(${ratio.toFixed(4)})`;
      ticking = false;
    }

    window.addEventListener(
      'scroll',
      () => {
        if (!ticking) {
          ticking = true;
          window.requestAnimationFrame(update);
        }
      },
      { passive: true }
    );
    update();
  }

  /* --------------------------------------------------------------------------
     Reveal Animations & Back To Top
     -------------------------------------------------------------------------- */
  function initRevealAndTop() {
    const backToTop = document.getElementById('backToTop');
    if (backToTop) {
      backToTop.addEventListener('click', () => {
        window.scrollTo({ top: 0, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
      });
    }

    const targets = Array.from(document.querySelectorAll('.reveal'));
    if (targets.length === 0) return;

    if (prefersReducedMotion() || !('IntersectionObserver' in window)) {
      targets.forEach((el) => el.classList.add('is-visible'));
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.remove('is-pending');
            entry.target.classList.add('is-visible');
            observer.unobserve(entry.target);
          }
        });
      },
      { rootMargin: '0px 0px -30px 0px', threshold: 0.05 }
    );

    targets.forEach((el) => {
      const rect = el.getBoundingClientRect();
      if (rect.top < window.innerHeight) {
        el.classList.add('is-visible');
      } else {
        el.classList.add('is-pending');
        observer.observe(el);
      }
    });
  }

  /* --------------------------------------------------------------------------
     Multi-Platform Metadata Sync & Copy Buttons
     -------------------------------------------------------------------------- */
  function setAllText(selector, value) {
    if (!value) return;
    document.querySelectorAll(selector).forEach((el) => {
      el.textContent = value;
    });
  }

  function setAllHref(selector, url) {
    if (!url || !/^https?:\/\//i.test(url)) return;
    document.querySelectorAll(selector).forEach((el) => {
      el.setAttribute('href', url);
    });
  }

  function renderReleaseNotes(items) {
    if (!Array.isArray(items) || items.length === 0) return;
    const list = document.querySelector('[data-release-notes]');
    if (!list) return;
    const checkSvg =
      '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" aria-hidden="true"><polyline points="20 6 9 17 4 12"></polyline></svg>';
    list.innerHTML = items
      .slice(0, 6)
      .map((line) => {
        const clean = String(line).replace(/^[•\-\*]\s*/, '').trim();
        return `<li>${checkSvg}<span>${escapeHtml(clean)}</span></li>`;
      })
      .join('');
  }

  function applyPlatformData(prefix, data) {
    if (!data) return;
    if (data.filename) setAllText(`[data-${prefix}-filename]`, data.filename);
    const formattedSize = formatBytes(data.size_bytes);
    if (formattedSize) {
      setAllText(`[data-${prefix}-size]`, formattedSize);
    }
    if (data.sha256 && /^[a-f0-9]{64}$/i.test(data.sha256)) {
      const normalized = data.sha256.toLowerCase();
      checksumStore[prefix === 'win' ? 'windows' : 'android'] = normalized;
      setAllText(`[data-${prefix}-sha256]`, normalized);
    }
    if (data.download_url) {
      setAllHref(`[data-${prefix}-download]`, data.download_url);
    }
  }

  function applyMetadata(meta) {
    if (meta.version) {
      setAllText('[data-site-version]', meta.version);
      setAllText('[data-site-status]', `Bản ổn định v${meta.version} · Windows x64 & Android 10+`);
    }
    if (meta.release_date) setAllText('[data-site-build-date]', meta.release_date);
    if (meta.release_url) setAllHref('[data-release-page]', meta.release_url);

    applyPlatformData('win', meta.windows);
    applyPlatformData('android', meta.android);
  }

  async function fetchJson(url) {
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 5500);
    try {
      const res = await fetch(url, { cache: 'no-store', signal: controller.signal });
      if (!res.ok) return null;
      return await res.json();
    } catch {
      return null;
    } finally {
      window.clearTimeout(timer);
    }
  }

  function compareSemver(a, b) {
    const pa = String(a || '').replace(/^v/i, '').split('.').map((n) => parseInt(n, 10) || 0);
    const pb = String(b || '').replace(/^v/i, '').split('.').map((n) => parseInt(n, 10) || 0);
    for (let i = 0; i < 3; i += 1) {
      const diff = (pa[i] || 0) - (pb[i] || 0);
      if (diff !== 0) return diff;
    }
    return 0;
  }

  async function syncMetadata() {
    let localSite = FALLBACK_SITE;
    const loadedLocal = await fetchJson('assets/site.json');
    if (loadedLocal && typeof loadedLocal === 'object') {
      localSite = {
        ...FALLBACK_SITE,
        ...loadedLocal,
        windows: { ...FALLBACK_SITE.windows, ...(loadedLocal.windows || {}) },
        android: { ...FALLBACK_SITE.android, ...(loadedLocal.android || {}) }
      };
    }
    applyMetadata(localSite);

    const [winRes, androidRes, ghRes] = await Promise.allSettled([
      fetchJson(WINDOWS_MANIFEST_URL),
      fetchJson(ANDROID_MANIFEST_URL),
      fetchJson(GITHUB_LATEST_API)
    ]);

    const winManifest = winRes.status === 'fulfilled' ? winRes.value : null;
    const androidManifest = androidRes.status === 'fulfilled' ? androidRes.value : null;
    const ghRelease = ghRes.status === 'fulfilled' ? ghRes.value : null;

    const remoteWinNewerOrEqual =
      winManifest && winManifest.version && compareSemver(winManifest.version, localSite.version) >= 0;
    const remoteAndroidNewerOrEqual =
      androidManifest &&
      androidManifest.version &&
      compareSemver(androidManifest.version, localSite.version) >= 0;
    const remoteGhNewerOrEqual =
      ghRelease && ghRelease.tag_name && compareSemver(ghRelease.tag_name, localSite.version) >= 0;

    const merged = {
      version: remoteWinNewerOrEqual ? winManifest.version : localSite.version,
      release_date: remoteWinNewerOrEqual && winManifest.release_date
        ? winManifest.release_date
        : localSite.release_date,
      release_url: remoteGhNewerOrEqual && ghRelease.html_url
        ? ghRelease.html_url
        : localSite.release_url,
      windows: { ...localSite.windows },
      android: { ...localSite.android }
    };

    if (remoteWinNewerOrEqual) {
      merged.windows.size_bytes = winManifest.file_size_bytes || merged.windows.size_bytes;
      merged.windows.sha256 = winManifest.sha256 || merged.windows.sha256;
      merged.windows.download_url = winManifest.download_url || merged.windows.download_url;
      if (Array.isArray(winManifest.changelog) && winManifest.changelog.length > 0) {
        renderReleaseNotes(winManifest.changelog);
      }
    }

    if (remoteAndroidNewerOrEqual) {
      merged.android.size_bytes = androidManifest.file_size_bytes || merged.android.size_bytes;
      merged.android.sha256 = androidManifest.sha256 || merged.android.sha256;
      merged.android.download_url = androidManifest.download_url || merged.android.download_url;
    }

    if (remoteGhNewerOrEqual && Array.isArray(ghRelease.assets)) {
      const exeAsset = ghRelease.assets.find((a) => /\.exe$/i.test(a.name));
      const apkAsset = ghRelease.assets.find((a) => /\.apk$/i.test(a.name));
      if (exeAsset && !merged.windows.size_bytes) {
        merged.windows.filename = exeAsset.name;
        merged.windows.size_bytes = exeAsset.size;
        merged.windows.download_url = exeAsset.browser_download_url;
      }
      if (apkAsset && !merged.android.size_bytes) {
        merged.android.filename = apkAsset.name;
        merged.android.size_bytes = apkAsset.size;
        merged.android.download_url = apkAsset.browser_download_url;
      }
    }

    applyMetadata(merged);
  }

  function initCopyButtons() {
    document.querySelectorAll('[data-win-copy]').forEach((btn) => {
      btn.addEventListener('click', () => copyText(checksumStore.windows, 'Windows'));
    });
    document.querySelectorAll('[data-android-copy]').forEach((btn) => {
      btn.addEventListener('click', () => copyText(checksumStore.android, 'Android'));
    });
  }

  document.addEventListener('DOMContentLoaded', () => {
    initMobileNav();
    initPlatformTabs();
    initHeroPreview();
    initScrollProgressFallback();
    initRevealAndTop();
    initCopyButtons();
    syncMetadata();
  });
})();
