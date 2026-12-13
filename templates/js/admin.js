(function () {
  // Light/dark switching lives in theme.js, which every admin page loads.

  // ==========================================================================
  // Sidebar: mark the current section
  // ==========================================================================
  var path = window.location.pathname.replace(/\/+$/, "") || "/";
  var navLinks = document.querySelectorAll(".sidebar-nav a");
  var best = null;
  Array.prototype.forEach.call(navLinks, function (link) {
    var href = link.getAttribute("href");
    var exact = link.hasAttribute("data-exact");
    var match = exact ? path === href : path === href || path.indexOf(href + "/") === 0;
    if (match && (!best || href.length > best.getAttribute("href").length)) best = link;
  });
  if (best) best.setAttribute("aria-current", "page");

  var isMac =
    (navigator.userAgentData && navigator.userAgentData.platform === "macOS") ||
    /Mac/.test(navigator.userAgent);
  var mod = isMac ? "metaKey" : "ctrlKey";

  // The form being edited. Never the sign-out form in the sidebar.
  function mainForm() {
    return (
      document.getElementById("editor") ||
      document.querySelector("#main-content form[method='post']")
    );
  }

  function submit(form) {
    if (form.requestSubmit) form.requestSubmit();
    else form.submit();
  }

  // ==========================================================================
  // Keyboard shortcuts
  // ==========================================================================
  document.addEventListener("keydown", function (e) {
    if (!e[mod]) return;
    var key = e.key.toLowerCase();
    if (key === "s" && !e.shiftKey) {
      var form = mainForm();
      if (!form) return;
      e.preventDefault();
      submit(form);
    } else if (key === "p" && e.shiftKey) {
      var editorForm = document.getElementById("editor");
      var status = document.getElementById("status");
      if (!editorForm || !status) return;
      e.preventDefault();
      status.value = "published";
      submit(editorForm);
    }
  });

  // ==========================================================================
  // Writing screen
  // ==========================================================================
  var editorForm = document.getElementById("editor");
  var editor = document.getElementById("body_markdown");
  if (!editorForm || !editor) return;

  var titleEl = document.getElementById("title");
  var statusEl = document.getElementById("status");
  var scheduledGroup = document.getElementById("scheduled-group");
  var slugEl = document.getElementById("slug");
  var slugPreview = document.getElementById("slug-preview");
  var wordCount = document.getElementById("word-count");
  var indicator = document.getElementById("autosave-indicator");

  // Grow a textarea with its content where field-sizing is not supported.
  var needsAutoGrow = !CSS.supports || !CSS.supports("field-sizing", "content");
  function autoGrow(area) {
    if (!needsAutoGrow || !area) return;
    area.style.height = "auto";
    area.style.height = area.scrollHeight + "px";
  }

  if (titleEl) {
    autoGrow(titleEl);
    titleEl.addEventListener("input", function () {
      autoGrow(titleEl);
      updateSlugPreview();
    });
    // A title is one line: Enter moves on to the body.
    titleEl.addEventListener("keydown", function (e) {
      if (e.key === "Enter") {
        e.preventDefault();
        editor.focus();
      }
    });
  }

  function slugify(text) {
    return text
      .toLowerCase()
      .normalize("NFKD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
  }

  function updateSlugPreview() {
    if (!slugPreview) return;
    var value = slugEl && slugEl.value.trim();
    slugPreview.textContent = value || (titleEl ? slugify(titleEl.value) : "");
  }
  if (slugEl) slugEl.addEventListener("input", updateSlugPreview);
  updateSlugPreview();

  function updateWordCount() {
    if (!wordCount) return;
    var words = editor.value.trim() ? editor.value.trim().split(/\s+/).length : 0;
    var minutes = Math.max(1, Math.round(words / 230));
    wordCount.textContent =
      words === 0
        ? ""
        : words.toLocaleString() + (words === 1 ? " word" : " words") +
          ", about " + minutes + (minutes === 1 ? " minute" : " minutes") + " to read";
  }
  updateWordCount();
  autoGrow(editor);
  editor.addEventListener("input", function () {
    updateWordCount();
    autoGrow(editor);
  });

  // Status: show the date field for scheduled posts and name the main button.
  var publishButton = editorForm.querySelector("[data-publish]");
  function syncStatus() {
    if (!statusEl) return;
    if (scheduledGroup) scheduledGroup.hidden = statusEl.value !== "scheduled";
    if (publishButton) {
      publishButton.textContent = statusEl.value === "scheduled" ? "Schedule" : "Publish";
    }
  }
  if (statusEl) statusEl.addEventListener("change", syncStatus);
  syncStatus();

  if (publishButton) {
    publishButton.addEventListener("click", function () {
      if (statusEl && statusEl.value !== "scheduled") statusEl.value = "published";
    });
  }

  // Preview and settings toggles. Settings start open on wide screens only.
  var settingsKey = "pebble_editor_settings";
  var settingsOpen = window.matchMedia("(min-width: 1101px)").matches;
  try {
    var savedSettings = localStorage.getItem(settingsKey);
    if (savedSettings) settingsOpen = savedSettings === "open";
  } catch (e) {}

  function setSettings(open) {
    editorForm.dataset.settings = open ? "open" : "closed";
    var button = editorForm.querySelector('[data-editor-toggle="settings"]');
    if (button) button.setAttribute("aria-pressed", open ? "true" : "false");
  }
  setSettings(settingsOpen);

  Array.prototype.forEach.call(editorForm.querySelectorAll("[data-editor-toggle]"), function (button) {
    button.addEventListener("click", function () {
      var what = button.getAttribute("data-editor-toggle");
      if (what === "settings") {
        var open = editorForm.dataset.settings !== "open";
        setSettings(open);
        try {
          localStorage.setItem(settingsKey, open ? "open" : "closed");
        } catch (e) {}
      } else if (what === "preview") {
        var previewing = editorForm.dataset.mode !== "preview";
        editorForm.dataset.mode = previewing ? "preview" : "write";
        button.setAttribute("aria-pressed", previewing ? "true" : "false");
        button.textContent = previewing ? "Write" : "Preview";
        if (!previewing) editor.focus();
      }
    });
  });

  // ==========================================================================
  // Markdown helpers
  // ==========================================================================
  function wrapSelection(before, after) {
    var start = editor.selectionStart;
    var end = editor.selectionEnd;
    var text = editor.value;
    editor.value = text.substring(0, start) + before + text.substring(start, end) + after + text.substring(end);
    editor.selectionStart = start + before.length;
    editor.selectionEnd = end + before.length;
    editor.focus();
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }

  // Insert a prefix at the start of the current line.
  function prefixLine(prefix) {
    var start = editor.selectionStart;
    var lineStart = editor.value.lastIndexOf("\n", start - 1) + 1;
    editor.value = editor.value.substring(0, lineStart) + prefix + editor.value.substring(lineStart);
    editor.selectionStart = editor.selectionEnd = start + prefix.length;
    editor.focus();
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }

  function insertAtCursor(text) {
    var start = editor.selectionStart;
    var value = editor.value;
    editor.value = value.substring(0, start) + text + value.substring(editor.selectionEnd);
    editor.selectionStart = editor.selectionEnd = start + text.length;
    editor.focus();
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }

  editor.addEventListener("keydown", function (e) {
    if (!e[mod]) return;
    var key = e.key.toLowerCase();
    if (key === "b") {
      e.preventDefault();
      wrapSelection("**", "**");
    } else if (key === "i") {
      e.preventDefault();
      wrapSelection("*", "*");
    } else if (key === "k") {
      e.preventDefault();
      wrapSelection("[", "](https://)");
    }
  });

  var shortcut = isMac ? "⌘" : "Ctrl+";
  var tools = [
    ["bold", "Bold (" + shortcut + "B)", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 5h6a3.5 3.5 0 0 1 0 7H7zM7 12h7a3.5 3.5 0 0 1 0 7H7z"/></svg>'],
    ["italic", "Italic (" + shortcut + "I)", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M14 5h5M5 19h5M15 5l-6 14"/></svg>'],
    ["link", "Link (" + shortcut + "K)", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/></svg>'],
    ["sep"],
    ["heading", "Heading", "H2"],
    ["quote", "Quote", '<svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M5 17c0-4 1.5-7 5-9l1 1.5C9 11 8.5 12.5 8.5 14H11v5H5zm8 0c0-4 1.5-7 5-9l1 1.5c-2 1.5-2.5 3-2.5 4.5H19v5h-6z"/></svg>'],
    ["ul", "Bulleted list", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.5" cy="6" r="1" fill="currentColor"/><circle cx="4.5" cy="12" r="1" fill="currentColor"/><circle cx="4.5" cy="18" r="1" fill="currentColor"/></svg>'],
    ["ol", "Numbered list", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M10 6h10M10 12h10M10 18h10M4 5h1.5v4M3.5 9h3M3.5 14.5c.5-1 2.8-1 2.8.4 0 1.2-2.8 2-2.8 3.6h3"/></svg>'],
    ["sep"],
    ["code", "Inline code", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 7l-5 5 5 5M16 7l5 5-5 5"/></svg>'],
    ["codeblock", "Code block", "```"],
    ["image", "Image", '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M21 16l-5-5-9 9"/></svg>']
  ];

  var toolbar = document.createElement("div");
  toolbar.className = "editor-toolbar";
  toolbar.setAttribute("role", "toolbar");
  toolbar.setAttribute("aria-label", "Formatting");
  tools.forEach(function (tool) {
    if (tool[0] === "sep") {
      var sep = document.createElement("span");
      sep.className = "sep";
      sep.setAttribute("aria-hidden", "true");
      toolbar.appendChild(sep);
      return;
    }
    var button = document.createElement("button");
    button.type = "button";
    button.dataset.action = tool[0];
    button.title = tool[1];
    button.setAttribute("aria-label", tool[1]);
    button.innerHTML = tool[2];
    toolbar.appendChild(button);
  });
  editor.parentNode.insertBefore(toolbar, editor);

  toolbar.addEventListener("click", function (e) {
    var button = e.target.closest("button");
    if (!button) return;
    switch (button.dataset.action) {
      case "bold": wrapSelection("**", "**"); break;
      case "italic": wrapSelection("*", "*"); break;
      case "link": wrapSelection("[", "](https://)"); break;
      case "heading": prefixLine("## "); break;
      case "quote": prefixLine("> "); break;
      case "ul": prefixLine("- "); break;
      case "ol": prefixLine("1. "); break;
      case "code": wrapSelection("`", "`"); break;
      case "codeblock": wrapSelection("\n```\n", "\n```\n"); break;
      case "image": insertAtCursor("![Describe the image](/media/)"); break;
    }
  });

  // ==========================================================================
  // Local backup of unsaved writing
  // ==========================================================================
  var autoSaveKey = "pebble_draft_" + window.location.pathname;
  function showStatus(text) {
    if (!indicator) return;
    indicator.textContent = text;
  }

  try {
    var savedDraft = localStorage.getItem(autoSaveKey);
    if (savedDraft && editor.value === "") {
      var draft = JSON.parse(savedDraft);
      if (draft.body && confirm("Restore the unsaved text from " + new Date(draft.ts).toLocaleString() + "?")) {
        editor.value = draft.body;
        if (draft.title && titleEl && titleEl.value === "") titleEl.value = draft.title;
        editor.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }
  } catch (e) {}

  var autoSaveTimer = null;
  editor.addEventListener("input", function () {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = setTimeout(function () {
      try {
        localStorage.setItem(autoSaveKey, JSON.stringify({
          body: editor.value,
          title: titleEl ? titleEl.value : "",
          ts: Date.now()
        }));
        showStatus("Backed up in this browser");
      } catch (e) {}
    }, 2000);
  });

  editorForm.addEventListener("submit", function () {
    try {
      localStorage.removeItem(autoSaveKey);
    } catch (e) {}
  });

  // ==========================================================================
  // Image upload by drag and drop or paste
  // ==========================================================================
  editor.addEventListener("dragover", function (e) {
    e.preventDefault();
    editor.classList.add("drag-over");
  });
  editor.addEventListener("dragleave", function () {
    editor.classList.remove("drag-over");
  });
  editor.addEventListener("drop", function (e) {
    e.preventDefault();
    editor.classList.remove("drag-over");
    if (e.dataTransfer.files.length > 0) uploadAndInsert(e.dataTransfer.files);
  });

  editor.addEventListener("paste", function (e) {
    var items = e.clipboardData && e.clipboardData.items;
    if (!items) return;
    for (var i = 0; i < items.length; i++) {
      if (items[i].type.indexOf("image") !== -1) {
        e.preventDefault();
        var file = items[i].getAsFile();
        if (file) uploadAndInsert([file]);
        return;
      }
    }
  });

  function uploadAndInsert(files) {
    var formData = new FormData();
    for (var i = 0; i < files.length; i++) formData.append("file", files[i]);
    var placeholder = "![Uploading...]()";
    insertAtCursor("\n" + placeholder + "\n");

    fetch("/admin/media", { method: "POST", body: formData, redirect: "manual" })
      .then(function () {
        // The upload redirects to the media library; read the newest file from it.
        return fetch("/admin/media");
      })
      .then(function (res) { return res.text(); })
      .then(function (html) {
        var match = html.match(/\/media\/([^"']+\.(?:webp|png|jpg|jpeg|gif|svg))/i);
        editor.value = editor.value.replace(
          placeholder,
          match ? "![Describe the image](/media/" + match[1] + ")" : "![Upload finished; pick the file from Media]()"
        );
        editor.dispatchEvent(new Event("input", { bubbles: true }));
      })
      .catch(function () {
        editor.value = editor.value.replace(placeholder, "![Upload failed]()");
        editor.dispatchEvent(new Event("input", { bubbles: true }));
      });
  }
})();
