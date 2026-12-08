(() => {
  const STYLE_ID = "sidefeed-enhance-style";
  const TITLEBAR_ID = "sidefeed-titlebar";
  const TITLEBAR_HEIGHT = 24;

  function injectStyles() {
    if (document.getElementById(STYLE_ID)) return;
    const style = document.createElement("style");
    style.id = STYLE_ID;
    style.textContent = `
      html {
        padding-top: ${TITLEBAR_HEIGHT}px !important;
        box-sizing: border-box;
      }
      html, body {
        overflow-x: hidden;
        scrollbar-width: none;
        background-color: #18191a;
      }
      ::-webkit-scrollbar { width: 0 !important; height: 0 !important; display: none !important; }
      #${TITLEBAR_ID} {
        position: fixed;
        top: 0;
        left: 0;
        right: 0;
        height: ${TITLEBAR_HEIGHT}px;
        z-index: 2147483647;
        display: flex;
        align-items: center;
        justify-content: space-between;
        background: #18191a;
        color: #e4e6eb;
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        font-family: system-ui, -apple-system, sans-serif;
        font-size: 11px;
        line-height: 1;
        user-select: none;
        -webkit-user-select: none;
        box-sizing: border-box;
      }
      #${TITLEBAR_ID} .sf-drag {
        flex: 1;
        height: 100%;
        display: flex;
        align-items: center;
        gap: 6px;
        padding-left: 8px;
        cursor: default;
      }
      #${TITLEBAR_ID} .sf-badge {
        width: 13px;
        height: 13px;
        border-radius: 3px;
        background: #1877f2;
        color: #ffffff;
        font-weight: 700;
        font-size: 10px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
      }
      #${TITLEBAR_ID} .sf-actions {
        display: flex;
        align-items: center;
        height: 100%;
      }
      #${TITLEBAR_ID} button {
        width: 30px;
        height: ${TITLEBAR_HEIGHT}px;
        border: none;
        margin: 0;
        padding: 0;
        background: transparent;
        color: #e4e6eb;
        font-size: 13px;
        line-height: 1;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        cursor: pointer;
      }
      #${TITLEBAR_ID} button:hover {
        background: rgba(255, 255, 255, 0.12);
      }
      #${TITLEBAR_ID} button.sf-close:hover {
        background: #e81123;
        color: #ffffff;
      }
    `;
    (document.head || document.documentElement).appendChild(style);
  }

  function injectTitlebar() {
    if (!document.body || document.getElementById(TITLEBAR_ID)) return;
    const bar = document.createElement("div");
    bar.id = TITLEBAR_ID;

    const drag = document.createElement("div");
    drag.className = "sf-drag";

    const badge = document.createElement("span");
    badge.className = "sf-badge";
    badge.textContent = "f";

    const label = document.createElement("span");
    label.textContent = "FB Mobile";

    drag.appendChild(badge);
    drag.appendChild(label);
    drag.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || e.target.closest("button")) return;
      window.__TAURI__?.window?.getCurrentWindow()?.startDragging();
    });

    const actions = document.createElement("div");
    actions.className = "sf-actions";

    const minBtn = document.createElement("button");
    minBtn.type = "button";
    minBtn.title = "Minimize";
    minBtn.textContent = "−";
    minBtn.addEventListener("click", () => {
      window.__TAURI__?.window?.getCurrentWindow()?.minimize();
    });

    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "sf-close";
    closeBtn.title = "Hide to tray";
    closeBtn.textContent = "×";
    closeBtn.addEventListener("click", () => {
      window.__TAURI__?.window?.getCurrentWindow()?.hide();
    });

    actions.appendChild(minBtn);
    actions.appendChild(closeBtn);
    bar.appendChild(drag);
    bar.appendChild(actions);
    document.body.prepend(bar);
  }

  function maybeOffsetElement(el) {
    if (!el || el.nodeType !== Node.ELEMENT_NODE) return;
    if (el.id === TITLEBAR_ID || el.dataset.sidefeedOffset === "1") return;
    const style = getComputedStyle(el);
    if ((style.position === "fixed" || style.position === "sticky") && style.top === "0px") {
      el.style.top = `${TITLEBAR_HEIGHT}px`;
      el.dataset.sidefeedOffset = "1";
    }
  }

  function offsetTopAnchoredElements(root) {
    if (!root || root.nodeType !== Node.ELEMENT_NODE) return;
    maybeOffsetElement(root);
    const elements = root.querySelectorAll("div, header, nav, section, aside");
    for (const el of elements) {
      maybeOffsetElement(el);
    }
  }

  const NAG_PATTERNS = [
    /\bopen in (?:the )?(?:facebook )?app\b/i,
    /\buse (?:the )?facebook app\b/i,
    /\bget (?:the )?facebook app\b/i,
    /\bopen app\b/i,
    /mở\s+(?:trong\s+|bằng\s+)?ứng\s+dụng/i,
    /dùng\s+ứng\s+dụng\s+facebook/i,
    /tải\s+ứng\s+dụng\s+facebook/i,
    /sử\s+dụng\s+ứng\s+dụng/i,
  ];

  const PROTECTED_SELECTOR =
    `#${TITLEBAR_ID}, header, nav, [role="article"], [role="dialog"], [role="feed"], [role="tablist"], [role="navigation"], [role="banner"], input, textarea, [contenteditable], form`;

  function matchesNag(text) {
    return NAG_PATTERNS.some((re) => re.test(text));
  }

  function isProtectedContainer(el) {
    if (!el || el === document.documentElement || el === document.body) return true;
    if (el.id === "root" || el.id === "viewport" || el.id === TITLEBAR_ID) return true;
    if (el.tagName === "HEADER" || el.tagName === "NAV") return true;
    return Boolean(el.closest(PROTECTED_SELECTOR) || el.querySelector(PROTECTED_SELECTOR));
  }

  function isCompactWrapper(el) {
    if (!el || isProtectedContainer(el)) return false;
    const text = (el.innerText || "").trim();
    if (text.length >= 160) return false;
    const rect = el.getBoundingClientRect();
    return rect.height <= 120;
  }

  function hideElement(el) {
    el.style.setProperty("display", "none", "important");
  }

  function hideAppNags(root) {
    if (!root || root.nodeType !== Node.ELEMENT_NODE) return;

    const deepLinks = root.querySelectorAll('a[href^="fb://"], a[href^="intent://"]');
    for (const link of deepLinks) {
      const wrapper = link.closest("div, section, footer, aside");
      if (wrapper && isCompactWrapper(wrapper)) {
        hideElement(wrapper);
      } else if (!isProtectedContainer(link)) {
        hideElement(link);
      }
    }

    const sigils = root.querySelectorAll('[data-sigil*="app-banner"], [data-sigil*="m-app-upsell"]');
    for (const el of sigils) {
      if (!isProtectedContainer(el)) {
        hideElement(el);
      }
    }

    const ctaElements = root.querySelectorAll('button, a, [role="button"]');
    for (const el of ctaElements) {
      if (el.closest(`#${TITLEBAR_ID}`)) continue;
      const text = (el.innerText || el.textContent || "").trim();
      if (!text || text.length > 80 || !matchesNag(text)) continue;

      const container = el.closest("div, section, footer, aside");
      if (container && !isProtectedContainer(container)) {
        const pos = getComputedStyle(container).position;
        const containerText = (container.innerText || "").trim();
        const rect = container.getBoundingClientRect();
        if (
          containerText.length < 160 &&
          rect.height <= 140 &&
          (pos === "fixed" || pos === "sticky" || isCompactWrapper(container))
        ) {
          hideElement(container);
          continue;
        }
      }
      if (!isProtectedContainer(el)) {
        hideElement(el);
      }
    }

    const candidates = root.querySelectorAll("div, section, footer, aside");
    for (const el of candidates) {
      if (isProtectedContainer(el)) continue;
      const text = (el.innerText || "").trim();
      if (!text || text.length > 140) continue;
      if (matchesNag(text)) {
        const rect = el.getBoundingClientRect();
        if (rect.height > 0 && rect.height <= 120) {
          hideElement(el);
        }
      }
    }
  }

  function initDomEnhancements() {
    injectStyles();
    if (!document.body) return;
    injectTitlebar();
    offsetTopAnchoredElements(document.body);
    hideAppNags(document.body);

    const observer = new MutationObserver((mutations) => {
      for (const mutation of mutations) {
        for (const node of mutation.addedNodes) {
          if (node.nodeType === Node.ELEMENT_NODE) {
            offsetTopAnchoredElements(node);
            hideAppNags(node);
          }
        }
      }
    });
    observer.observe(document.body, { childList: true, subtree: true });
  }

  window.addEventListener(
    "keydown",
    (e) => {
      if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          window.history.back();
          return;
        }
        if (e.key === "ArrowRight") {
          e.preventDefault();
          window.history.forward();
          return;
        }
      }
      if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "r")) {
        e.preventDefault();
        window.location.reload();
      }
    },
    true
  );

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", initDomEnhancements, { once: true });
  } else {
    initDomEnhancements();
  }
})();
