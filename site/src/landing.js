(function () {
  "use strict";

  var reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  function esc(value) {
    return String(value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  /* Preloader: let the page in quickly, keep a CSS fallback if JS is slow */
  var preloader = document.getElementById("preloader");
  var preloaderHidden = false;
  function hidePreloader() {
    if (preloaderHidden || !preloader) return;
    preloaderHidden = true;
    preloader.classList.add("done");
    window.setTimeout(
      function () {
        preloader.hidden = true;
      },
      reduceMotion.matches ? 0 : 300,
    );
  }
  if (reduceMotion.matches) {
    if (preloader) preloader.hidden = true;
    preloaderHidden = true;
  } else {
    var scheduleHide = function () {
      window.setTimeout(hidePreloader, 260);
    };
    if (document.readyState === "complete") scheduleHide();
    else window.addEventListener("load", scheduleHide);
  }
  window.setTimeout(hidePreloader, 1400);

  /* Header backing on scroll */
  var header = document.getElementById("site-header");
  function onScroll() {
    if (!header) return;
    header.classList.toggle("scrolled", window.scrollY > 8);
  }
  window.addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  /* Mobile menu */
  var burger = document.getElementById("burger");
  var menu = document.getElementById("mobile-menu");
  var menuOpen = false;
  function setMenu(next, returnFocus) {
    if (!burger || !menu) return;
    menuOpen = next;
    burger.setAttribute("aria-expanded", String(menuOpen));
    burger.setAttribute("aria-label", menuOpen ? "Close menu" : "Open menu");
    menu.classList.toggle("open", menuOpen);
    menu.setAttribute("aria-hidden", String(!menuOpen));
    if (menuOpen) menu.removeAttribute("inert");
    else menu.setAttribute("inert", "");
    document.body.classList.toggle("menu-open", menuOpen);
    if (header) header.classList.toggle("menu-open", menuOpen);
    if (!menuOpen && returnFocus) burger.focus();
  }
  if (burger && menu) {
    burger.addEventListener("click", function () {
      setMenu(!menuOpen, false);
    });
    menu.querySelectorAll("a").forEach(function (link) {
      link.addEventListener("click", function () {
        setMenu(false, false);
      });
    });
    window.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && menuOpen) setMenu(false, true);
    });
    window.addEventListener("resize", function () {
      if (window.innerWidth > 1040 && menuOpen) setMenu(false, false);
    });
  }

  /* Scrollspy for the desktop nav */
  var navLinks = Array.prototype.slice.call(document.querySelectorAll("[data-nav]"));
  if ("IntersectionObserver" in window && navLinks.length) {
    var byId = {};
    navLinks.forEach(function (link) {
      byId[link.getAttribute("data-nav")] = link;
    });
    var spy = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          navLinks.forEach(function (link) {
            link.removeAttribute("aria-current");
          });
          var active = byId[entry.target.id];
          if (active) active.setAttribute("aria-current", "true");
        });
      },
      { rootMargin: "-42% 0px -52% 0px", threshold: 0 },
    );
    Object.keys(byId).forEach(function (id) {
      var section = document.getElementById(id);
      if (section) spy.observe(section);
    });
  }

  /* Hero tape: built-in demo recording derived from the app's demo generator */
  var heroDataEl = document.getElementById("hero-data");
  var plot = document.querySelector("[data-hero-plot]");
  var tape = document.querySelector(".tape");
  var cursor = document.querySelector("[data-hero-cursor]");
  var cursorLabel = document.querySelector("[data-hero-cursor-label]");
  var svg = document.querySelector("[data-hero-svg]");
  var axis = document.querySelector("[data-hero-axis]");
  var lanesEl = document.querySelector("[data-hero-lanes]");
  var timeEl = document.querySelector("[data-hero-time]");
  var cpuLiveEl = document.querySelector("[data-hero-cpu]");
  var runningEl = document.querySelector("[data-hero-running]");
  var cpuLabelEl = document.querySelector("[data-hero-cpu-label]");
  var note = document.querySelector("[data-hero-note]");
  var keycap = document.getElementById("snap-key");

  if (heroDataEl && plot && svg && cursor && tape) {
    var hero = JSON.parse(heroDataEl.textContent);
    var samples = hero.samples;
    var count = samples.length;
    var duration = hero.duration;
    var index = 0;
    for (var i = 0; i < count; i++) {
      if (samples[i].c > samples[index].c) index = i;
    }
    var targetX = ((index + 0.5) / count) * 100;
    var currentX = targetX;
    var raf = 0;
    var defaultNote = note ? note.textContent : "";
    var snapTimer = 0;

    /* Axis ticks */
    if (axis) {
      [0, 0.25, 0.5, 0.75, 1].forEach(function (f) {
        var tick = document.createElement("span");
        tick.style.left = (f * 100).toFixed(1) + "%";
        tick.textContent = Math.round(f * duration) + " s";
        axis.appendChild(tick);
      });
    }

    /* SVG chart */
    var NS = "http://www.w3.org/2000/svg";
    function svgEl(name, attrs) {
      var el = document.createElementNS(NS, name);
      Object.keys(attrs).forEach(function (key) {
        el.setAttribute(key, String(attrs[key]));
      });
      return el;
    }
    var W = 1000;
    var H = 180;
    var baseY = 170;
    var topY = 10;
    function yFor(cpu) {
      return baseY - (cpu / 100) * (baseY - topY);
    }
    [topY, (topY + baseY) / 2, baseY].forEach(function (y) {
      svg.appendChild(
        svgEl("line", {
          x1: 0,
          x2: W,
          y1: y,
          y2: y,
          stroke: "var(--soft)",
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });

    var points = [];
    for (var s = 0; s < count; s++) {
      var x1 = (s / count) * W;
      var x2 = ((s + 1) / count) * W;
      var y = yFor(samples[s].c);
      points.push(x1.toFixed(2) + "," + y.toFixed(2) + " " + x2.toFixed(2) + "," + y.toFixed(2));
    }
    var pointString = points.join(" ");
    svg.appendChild(
      svgEl("polygon", {
        points: "0," + baseY + " " + pointString + " " + W + "," + baseY,
        fill: "var(--chart)",
        "fill-opacity": "0.06",
      }),
    );

    var selA = hero.selection[0];
    var selB = hero.selection[1];
    var selection = svgEl("g", { class: "tape-selection" });
    var sx1 = (selA / duration) * W;
    var sx2 = (selB / duration) * W;
    selection.appendChild(
      svgEl("rect", {
        x: sx1,
        y: 0,
        width: sx2 - sx1,
        height: H,
        fill: "var(--chart)",
        "fill-opacity": "0.1",
      }),
    );
    [sx1, sx2].forEach(function (x) {
      selection.appendChild(
        svgEl("line", {
          x1: x,
          x2: x,
          y1: 0,
          y2: H,
          stroke: "var(--chart)",
          "stroke-width": 1.2,
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });
    svg.appendChild(selection);
    svg.appendChild(
      svgEl("polyline", {
        points: pointString,
        fill: "none",
        stroke: "var(--chart)",
        "stroke-width": 2,
        "stroke-linejoin": "miter",
        "vector-effect": "non-scaling-stroke",
      }),
    );

    /* Process lanes */
    var laneEls = {};
    if (lanesEl) {
      hero.lanes.forEach(function (lane) {
        var row = document.createElement("div");
        row.className = "tape-lane";
        row.setAttribute("data-lane", String(lane.id));
        var pctLeft = (lane.start / duration) * 100;
        var pctWidth = ((lane.end - lane.start) / duration) * 100;
        row.innerHTML =
          '<span class="tape-lane-name">' +
          esc(lane.label) +
          "<small>" +
          esc(lane.role) +
          "</small></span>" +
          '<span class="tape-lane-track"><i class="tape-lane-bar" style="left:' +
          pctLeft.toFixed(3) +
          "%;width:" +
          pctWidth.toFixed(3) +
          '%"></i></span>' +
          '<span class="tape-lane-time">' +
          esc(lane.start + " to " + lane.end + " s") +
          "</span>";
        lanesEl.appendChild(row);
        laneEls[lane.id] = row;
      });
    }

    function paintCursor() {
      cursor.style.left = currentX.toFixed(3) + "%";
    }
    function tick() {
      var diff = targetX - currentX;
      if (Math.abs(diff) < 0.04) {
        currentX = targetX;
        paintCursor();
        raf = 0;
        return;
      }
      currentX += diff * 0.22;
      paintCursor();
      raf = window.requestAnimationFrame(tick);
    }
    function moveCursor() {
      if (reduceMotion.matches) {
        if (raf) {
          window.cancelAnimationFrame(raf);
          raf = 0;
        }
        currentX = targetX;
        paintCursor();
        return;
      }
      if (!raf) raf = window.requestAnimationFrame(tick);
    }

    function render() {
      var sample = samples[index];
      var label = index + " s";
      if (timeEl) timeEl.textContent = label;
      if (cursorLabel) cursorLabel.textContent = label;
      if (cpuLabelEl) cpuLabelEl.textContent = sample.c + "%";
      if (cpuLiveEl) cpuLiveEl.textContent = sample.c + "% system CPU";
      var running = sample.active
        .map(function (id) {
          return hero.names[String(id)] || String(id);
        })
        .join(", ");
      if (runningEl) runningEl.textContent = running;
      plot.setAttribute("aria-valuenow", String(index));
      plot.setAttribute(
        "aria-valuetext",
        label + ", " + sample.c + " percent system CPU, running " + running,
      );
      hero.lanes.forEach(function (lane) {
        var el = laneEls[lane.id];
        if (el) el.classList.toggle("active", index <= lane.through);
      });
      targetX = ((index + 0.5) / count) * 100;
      moveCursor();
    }

    function setIndex(next) {
      var clamped = Math.max(0, Math.min(count - 1, next));
      if (clamped === index) return;
      index = clamped;
      render();
    }

    function pick(clientX) {
      var rect = plot.getBoundingClientRect();
      if (!rect.width) return;
      var frac = (clientX - rect.left) / rect.width;
      frac = Math.max(0, Math.min(0.999999, frac));
      setIndex(Math.floor(frac * count));
    }

    var dragging = false;
    plot.addEventListener("pointerdown", function (event) {
      dragging = true;
      try {
        plot.setPointerCapture(event.pointerId);
      } catch (e) {}
      pick(event.clientX);
    });
    plot.addEventListener("pointermove", function (event) {
      if (dragging || event.pointerType === "mouse") pick(event.clientX);
    });
    function endDrag(event) {
      dragging = false;
      try {
        plot.releasePointerCapture(event.pointerId);
      } catch (e) {}
    }
    plot.addEventListener("pointerup", endDrag);
    plot.addEventListener("pointercancel", endDrag);
    plot.addEventListener("keydown", function (event) {
      if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
        event.preventDefault();
        setIndex(index - 1);
      } else if (event.key === "ArrowRight" || event.key === "ArrowUp") {
        event.preventDefault();
        setIndex(index + 1);
      } else if (event.key === "Home") {
        event.preventDefault();
        setIndex(0);
      } else if (event.key === "End") {
        event.preventDefault();
        setIndex(count - 1);
      } else if (event.key === "PageUp") {
        event.preventDefault();
        setIndex(index - 5);
      } else if (event.key === "PageDown") {
        event.preventDefault();
        setIndex(index + 5);
      }
    });

    function snap() {
      if (!note) return;
      note.textContent = "Snapshot captured: 18 s, 19 frames, peak 99%. It stays on this computer.";
      note.classList.add("snap-flash");
      if (keycap) {
        keycap.classList.add("pressed");
        window.setTimeout(function () {
          keycap.classList.remove("pressed");
        }, 180);
      }
      tape.classList.remove("snap-pulse");
      void tape.offsetWidth;
      tape.classList.add("snap-pulse");
      window.clearTimeout(snapTimer);
      snapTimer = window.setTimeout(function () {
        note.textContent = defaultNote;
        note.classList.remove("snap-flash");
      }, 5200);
    }
    if (keycap) keycap.addEventListener("click", snap);
    window.addEventListener("keydown", function (event) {
      if (event.key === "F8" && event.ctrlKey && event.altKey) {
        event.preventDefault();
        snap();
      }
    });

    paintCursor();
    render();
  }

  /* Copy build command */
  var copyButton = document.getElementById("copy-build");
  var copyStatus = document.getElementById("copy-status");
  if (copyButton) {
    copyButton.addEventListener("click", function () {
      var text = copyButton.getAttribute("data-copy") || "";
      var done = function () {
        if (!copyStatus) return;
        copyStatus.textContent = "Copied";
        window.setTimeout(function () {
          copyStatus.textContent = "";
        }, 1800);
      };
      var fallback = function () {
        var area = document.createElement("textarea");
        area.value = text;
        area.setAttribute("readonly", "");
        area.style.position = "fixed";
        area.style.left = "-9999px";
        document.body.appendChild(area);
        area.select();
        try {
          document.execCommand("copy");
        } catch (e) {}
        document.body.removeChild(area);
        done();
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, fallback);
      } else {
        fallback();
      }
    });
  }

  /* FAQ accordion: smooth open and close, one item at a time */
  var faqButtons = Array.prototype.slice.call(document.querySelectorAll(".faq-q"));
  faqButtons.forEach(function (button) {
    var item = button.closest(".faq-item");
    var panel = item ? item.querySelector(".faq-a") : null;
    if (panel) panel.setAttribute("aria-hidden", "true");
    button.addEventListener("click", function () {
      var wasOpen = button.getAttribute("aria-expanded") === "true";
      faqButtons.forEach(function (other) {
        var otherItem = other.closest(".faq-item");
        var otherPanel = otherItem ? otherItem.querySelector(".faq-a") : null;
        other.setAttribute("aria-expanded", "false");
        if (otherItem) otherItem.classList.remove("open");
        if (otherPanel) otherPanel.setAttribute("aria-hidden", "true");
      });
      if (!wasOpen) {
        button.setAttribute("aria-expanded", "true");
        if (item) item.classList.add("open");
        if (panel) panel.setAttribute("aria-hidden", "false");
      }
    });
  });
})();
