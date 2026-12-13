// Loaded in <head> so the saved light/dark choice applies before first paint.
(function () {
    var root = document.documentElement;
    try {
        var saved = localStorage.getItem("theme");
        if (saved === "dark" || saved === "light") root.classList.add("theme-" + saved);
    } catch (e) {}

    function isDark() {
        return (
            root.classList.contains("theme-dark") ||
            (!root.classList.contains("theme-light") &&
                window.matchMedia("(prefers-color-scheme: dark)").matches)
        );
    }

    function setupToggle() {
        var toggle = document.getElementById("theme-toggle");
        if (!toggle) return;
        toggle.addEventListener("click", function () {
            var next = isDark() ? "light" : "dark";
            root.classList.remove("theme-dark", "theme-light");
            root.classList.add("theme-" + next);
            try {
                localStorage.setItem("theme", next);
            } catch (e) {}
        });
    }

    // Label each highlighted code block with its language and add a copy button.
    function setupCodeBlocks() {
        var blocks = document.querySelectorAll(".content pre.code-block");
        Array.prototype.forEach.call(blocks, function (pre) {
            var code = pre.querySelector("code");
            if (!code || pre.querySelector(".code-tools")) return;
            var first = code.firstChild;
            if (first && first.nodeType === 3 && first.nodeValue.charAt(0) === "\n") {
                first.nodeValue = first.nodeValue.slice(1);
            }
            var match = /language-([\w+#.-]+)/.exec(code.className);
            var lang = match && match[1] !== "text" ? match[1] : "";

            var bar = document.createElement("div");
            bar.className = "code-tools";
            var label = document.createElement("span");
            label.textContent = lang;
            bar.appendChild(label);

            if (navigator.clipboard) {
                var button = document.createElement("button");
                button.type = "button";
                button.textContent = "Copy";
                button.addEventListener("click", function () {
                    navigator.clipboard.writeText(code.innerText).then(function () {
                        button.textContent = "Copied";
                        setTimeout(function () {
                            button.textContent = "Copy";
                        }, 1500);
                    });
                });
                bar.appendChild(button);
            }
            pre.insertBefore(bar, code);
        });
    }

    function ready() {
        setupToggle();
        setupCodeBlocks();
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", ready);
    } else {
        ready();
    }
})();
