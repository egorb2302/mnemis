(function () {
  "use strict";

  var reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  const menu = document.querySelector(".demoMenu");
  const header = document.querySelector(".demoHeader");
  const closeMenu = () => menu.setAttribute("aria-expanded", "false");
  menu.addEventListener("click", () => {
    menu.setAttribute("aria-expanded", String(menu.getAttribute("aria-expanded") !== "true"));
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && menu.getAttribute("aria-expanded") === "true") {
      closeMenu();
      menu.focus();
    }
  });
  for (const type of ["pointerdown", "focusin"]) {
    document.addEventListener(type, event => {
      if (!header.contains(event.target)) closeMenu();
    });
  }
  header.querySelector("nav").addEventListener("click", closeMenu);
  matchMedia("(max-width: 760px)").addEventListener("change", closeMenu);

  function esc(value) {
    return String(value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  /* Preloader */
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
      reduceMotion.matches ? 0 : 260,
    );
  }
  if (reduceMotion.matches) {
    if (preloader) preloader.hidden = true;
    preloaderHidden = true;
  } else {
    var scheduleHide = function () {
      window.setTimeout(hidePreloader, 180);
    };
    if (document.readyState === "complete") scheduleHide();
    else window.addEventListener("load", scheduleHide);
  }
  window.setTimeout(hidePreloader, 1200);

  /* Data */
  var config = JSON.parse(document.getElementById("demo-config").textContent);
  var report = JSON.parse(document.getElementById("report-data").textContent);
  var duration = report.durationMs;
  var durationSec = Math.round(duration / 1000);
  var gaps = (report.gaps || []).slice();
  var marks = report.marks || [];
  var processes = report.processes.slice();
  var byId = new Map();
  processes.forEach(function (p) {
    byId.set(p.id, p);
  });
  var samples = report.samples.map(function (raw) {
    var rowById = new Map();
    raw[5].forEach(function (row) {
      rowById.set(row[0], row);
    });
    return {
      a: raw[0],
      b: raw[1],
      cpu: raw[2] == null ? null : raw[2] / 100,
      available: raw[3],
      commit: raw[4] == null ? null : raw[4] / 100,
      rows: raw[5],
      rowById: rowById,
    };
  });

  function secOf(ms) {
    return Math.round(ms / 1000);
  }
  function secLabel(ms) {
    return secOf(ms) + " s";
  }
  function interval(a, b) {
    return secOf(a) + " s to " + secOf(b) + " s";
  }
  function pct(v) {
    if (v == null || !isFinite(v)) return "-";
    return (
      v.toLocaleString("en-US", { maximumFractionDigits: 1, minimumFractionDigits: 0 }) + "%"
    );
  }
  function num(v) {
    if (v == null || !isFinite(v)) return "-";
    return v.toLocaleString("en-US", { maximumFractionDigits: 1 });
  }
  function signed(v) {
    if (v == null || !isFinite(v)) return "-";
    var text = v.toLocaleString("en-US", { maximumFractionDigits: 1 });
    return (v > 0 ? "+" : "") + text;
  }
  function nameOf(id) {
    var label = config.labels && config.labels[String(id)];
    if (label) return label;
    return { name: "Process " + id, role: "" };
  }
  function relationText(p) {
    if (p.relation === "root") return "root";
    if (p.relation === "observed") return "observed child of " + p.parentId;
    return "unknown relation";
  }
  function setText(selector, text) {
    var el = document.querySelector(selector);
    if (el) el.textContent = text;
  }

  /* Summary metrics, derived only from the report data */
  var peakCpu = -1;
  var peakSample = samples[0];
  var weighted = 0;
  var cpuTime = 0;
  var commitTime = 0;
  var minAvailSample = null;
  var maxAvail = 1;
  samples.forEach(function (s) {
    var dt = s.b - s.a;
    if (s.cpu != null) {
      cpuTime += dt;
      weighted += s.cpu * dt;
      if (s.cpu > peakCpu) {
        peakCpu = s.cpu;
        peakSample = s;
      }
    }
    if (s.commit != null) commitTime += dt;
    if (s.available != null) {
      if (!minAvailSample || s.available < minAvailSample.available) minAvailSample = s;
      if (s.available > maxAvail) maxAvail = s.available;
    }
  });
  var avgCpu = cpuTime > 0 ? weighted / cpuTime : null;
  var coverage = (cpuTime / duration) * 100;
  var totalGapMs = gaps.reduce(function (sum, g) {
    return sum + (g[1] - g[0]);
  }, 0);

  var summaryLabel = document.querySelector("[data-summary-label]");
  var summaryValue = document.querySelector("[data-summary-value]");
  var summaryUnit = document.querySelector("[data-summary-unit]");
  var summarySub = document.querySelector("[data-summary-sub]");
  if (config.headlineMetric === "minAvailable" && minAvailSample) {
    if (summaryLabel) summaryLabel.textContent = "Lowest available memory";
    if (summaryValue) summaryValue.textContent = minAvailSample.available.toLocaleString("en-US");
    if (summaryUnit) summaryUnit.textContent = "MiB";
    if (summarySub) {
      summarySub.textContent =
        "Available memory started at " +
        samples[0].available.toLocaleString("en-US") +
        " MiB and ended at " +
        samples[samples.length - 1].available.toLocaleString("en-US") +
        " MiB. System CPU peaked at " +
        pct(peakCpu) +
        ".";
    }
  } else {
    if (summaryLabel) summaryLabel.textContent = "System CPU peak";
    if (summaryValue) summaryValue.textContent = num(peakCpu);
    if (summaryUnit) summaryUnit.textContent = "%";
    if (summarySub) {
      summarySub.textContent =
        "Average " +
        pct(avgCpu) +
        " over " +
        durationSec +
        " s, peak at " +
        secOf(peakSample.a) +
        " s. " +
        samples.length +
        " samples, " +
        processes.length +
        " processes.";
    }
  }
  setText("[data-summary-duration]", durationSec + " s");
  setText("[data-summary-samples]", String(samples.length));
  setText(
    "[data-summary-gaps]",
    gaps.length ? gaps.length + " (" + secOf(totalGapMs) + " s missing)" : "0",
  );
  setText("[data-summary-processes]", String(processes.length));
  setText("[data-summary-avg-cpu]", pct(avgCpu));
  setText("[data-summary-coverage]", Math.round(coverage) + "%");

  /* Gap note */
  var gapNote = document.querySelector("[data-gap-note]");
  if (gapNote && gaps.length) {
    gapNote.hidden = false;
    gapNote.textContent = gaps
      .map(function (g) {
        return (
          "Gap: " +
          secLabel(g[0]) +
          " to " +
          secLabel(g[1]) +
          " (" +
          g[2] +
          "), " +
          secOf(g[1] - g[0]) +
          " s with no samples."
        );
      })
      .join(" ");
  }

  /* Timeline SVG */
  var NS = "http://www.w3.org/2000/svg";
  function svgEl(name, attrs) {
    var el = document.createElementNS(NS, name);
    Object.keys(attrs).forEach(function (key) {
      el.setAttribute(key, String(attrs[key]));
    });
    return el;
  }
  var tlSvg = document.querySelector("[data-tl-svg]");
  var plot = document.querySelector("[data-plot]");
  var cursor = document.querySelector("[data-tl-cursor]");
  var cursorLabel = document.querySelector("[data-tl-time]");
  var scrubber = document.querySelector("[data-scrubber]");
  var sampleLabel = document.querySelector("[data-sample-label]");
  var nowEl = document.querySelector("[data-now]");
  var valCpu = document.querySelector('[data-val="cpu"]');
  var valMem = document.querySelector('[data-val="mem"]');
  var valCom = document.querySelector('[data-val="com"]');
  var axisEl = document.querySelector("[data-axis]");

  if (tlSvg) {
    var W = 1000;
    var H = 240;
    var CPU_TOP = 8;
    var CPU_BOTTOM = 116;
    var MEM_TOP = 140;
    var MEM_BOTTOM = 176;
    var COM_TOP = 196;
    var COM_BOTTOM = 236;
    function xOf(t) {
      return (t / duration) * W;
    }

    /* Hatch pattern for gaps */
    var defs = svgEl("defs", {});
    var pattern = svgEl("pattern", {
      id: "gapHatch",
      width: 8,
      height: 8,
      patternUnits: "userSpaceOnUse",
      patternTransform: "rotate(45)",
    });
    pattern.appendChild(
      svgEl("line", {
        x1: 0,
        y1: 0,
        x2: 0,
        y2: 8,
        stroke: "var(--strong)",
        "stroke-width": 2,
      }),
    );
    defs.appendChild(pattern);
    tlSvg.appendChild(defs);

    [120, 180].forEach(function (y) {
      tlSvg.appendChild(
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
    gaps.forEach(function (g) {
      tlSvg.appendChild(
        svgEl("rect", {
          x: xOf(g[0]),
          y: 0,
          width: xOf(g[1]) - xOf(g[0]),
          height: H,
          fill: "url(#gapHatch)",
        }),
      );
    });

    function runsFor(predicate) {
      var out = [];
      var current = [];
      var prev = null;
      samples.forEach(function (s) {
        var ok = predicate(s);
        var connected = prev && prev.b === s.a;
        if (!ok) {
          if (current.length) out.push(current);
          current = [];
        } else if (current.length && connected) {
          current.push(s);
        } else {
          if (current.length) out.push(current);
          current = [s];
        }
        prev = s;
      });
      if (current.length) out.push(current);
      return out;
    }

    function stepPoints(run, yFor) {
      var chunks = [];
      run.forEach(function (s) {
        var y = yFor(s);
        var x1 = xOf(s.a).toFixed(2);
        var x2 = xOf(s.b).toFixed(2);
        chunks.push(x1 + "," + y.toFixed(2) + " " + x2 + "," + y.toFixed(2));
      });
      return { points: chunks.join(" "), firstX: xOf(run[0].a), lastX: xOf(run[run.length - 1].b) };
    }

    runsFor(function (s) {
      return s.cpu != null;
    }).forEach(function (run) {
      var built = stepPoints(run, function (s) {
        return CPU_BOTTOM - (s.cpu / 100) * (CPU_BOTTOM - CPU_TOP);
      });
      tlSvg.appendChild(
        svgEl("polygon", {
          points:
            built.firstX.toFixed(2) +
            "," +
            CPU_BOTTOM +
            " " +
            built.points +
            " " +
            built.lastX.toFixed(2) +
            "," +
            CPU_BOTTOM,
          fill: "var(--chart)",
          "fill-opacity": "0.06",
        }),
      );
      tlSvg.appendChild(
        svgEl("polyline", {
          points: built.points,
          fill: "none",
          stroke: "var(--chart)",
          "stroke-width": 2,
          "stroke-linejoin": "miter",
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });

    runsFor(function (s) {
      return s.available != null;
    }).forEach(function (run) {
      var built = stepPoints(run, function (s) {
        return MEM_BOTTOM - (s.available / maxAvail) * (MEM_BOTTOM - MEM_TOP);
      });
      tlSvg.appendChild(
        svgEl("polyline", {
          points: built.points,
          fill: "none",
          stroke: "var(--mid)",
          "stroke-width": 1.6,
          "stroke-linejoin": "miter",
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });

    runsFor(function (s) {
      return s.commit != null;
    }).forEach(function (run) {
      var built = stepPoints(run, function (s) {
        return COM_BOTTOM - (s.commit / 100) * (COM_BOTTOM - COM_TOP);
      });
      tlSvg.appendChild(
        svgEl("polyline", {
          points: built.points,
          fill: "none",
          stroke: "var(--series)",
          "stroke-width": 1.5,
          "stroke-linejoin": "miter",
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });

    marks.forEach(function (mark) {
      var x = xOf(mark[0]);
      tlSvg.appendChild(
        svgEl("line", {
          x1: x,
          x2: x,
          y1: 0,
          y2: H,
          stroke: "var(--chart)",
          "stroke-width": 1,
          "stroke-dasharray": "3 4",
          opacity: 0.55,
          "vector-effect": "non-scaling-stroke",
        }),
      );
    });
  }

  /* Axis ticks */
  if (axisEl) {
    var tickStep =
      durationSec % 4 === 0 ? durationSec / 4 : durationSec % 3 === 0 ? durationSec / 3 : durationSec / 5;
    for (var t = 0; t <= durationSec + 0.001; t += tickStep) {
      var tick = document.createElement("span");
      tick.style.left = ((t / durationSec) * 100).toFixed(3) + "%";
      tick.textContent = Math.round(t) + " s";
      axisEl.appendChild(tick);
    }
  }

  /* Presence lanes */
  var presenceEl = document.querySelector("[data-presence]");
  var presenceRows = new Map();
  if (presenceEl) {
    processes.forEach(function (p) {
      var label = nameOf(p.id);
      var segments = [];
      var current = null;
      samples.forEach(function (s) {
        if (!s.rowById.has(p.id)) {
          current = null;
          return;
        }
        if (current && current.end === s.a) {
          current.end = s.b;
        } else {
          current = { start: s.a, end: s.b };
          segments.push(current);
        }
      });
      var rangeText = segments.length
        ? segments
            .map(function (seg) {
              return secOf(seg.start) + " to " + secOf(seg.end) + " s";
            })
            .join(", ")
        : "not observed";
      var bars = segments
        .map(function (seg) {
          var left = (seg.start / duration) * 100;
          var width = ((seg.end - seg.start) / duration) * 100;
          return (
            '<i style="left:' +
            left.toFixed(3) +
            "%;width:" +
            width.toFixed(3) +
            '%"></i>'
          );
        })
        .join("");
      var row = document.createElement("div");
      row.className = "presenceRow";
      row.setAttribute("data-presence-row", String(p.id));
      row.innerHTML =
        '<span class="presenceName"><b>Process ' +
        p.id +
        " · " +
        esc(label.name) +
        "</b><small>" +
        esc(label.role + " · " + rangeText) +
        '</small></span><span class="presenceTrack">' +
        bars +
        "</span>";
      presenceEl.appendChild(row);
      presenceRows.set(p.id, row);
    });
  }

  /* Process aggregates over the whole recording */
  function aggregate(id) {
    var observed = samples
      .filter(function (s) {
        return s.rowById.has(id);
      })
      .map(function (s) {
        return { s: s, row: s.rowById.get(id) };
      });
    var cpuValues = [];
    var privValues = [];
    var workValues = [];
    observed.forEach(function (o) {
      if (o.row[1] != null) cpuValues.push(o.row[1] / 100);
      if (o.row[2] != null) privValues.push(o.row[2]);
      if (o.row[3] != null) workValues.push(o.row[3]);
    });
    var segments = [];
    observed.forEach(function (o) {
      if (segments.length && segments[segments.length - 1].end === o.s.a) {
        segments[segments.length - 1].end = o.s.b;
      } else {
        segments.push({ start: o.s.a, end: o.s.b });
      }
    });
    var firstPriv = privValues.length ? privValues[0] : null;
    var lastPriv = privValues.length ? privValues[privValues.length - 1] : null;
    var sumCpu = cpuValues.reduce(function (a, b) {
      return a + b;
    }, 0);
    return {
      id: id,
      observed: observed.length,
      total: samples.length,
      segments: segments,
      firstSample: observed.length ? observed[0].s : null,
      lastSample: observed.length ? observed[observed.length - 1].s : null,
      peakCpu: cpuValues.length ? Math.max.apply(null, cpuValues) : null,
      avgCpu: cpuValues.length ? sumCpu / cpuValues.length : null,
      firstPriv: firstPriv,
      lastPriv: lastPriv,
      delta: firstPriv != null && lastPriv != null ? lastPriv - firstPriv : null,
      peakPriv: privValues.length ? Math.max.apply(null, privValues) : null,
      peakWork: workValues.length ? Math.max.apply(null, workValues) : null,
    };
  }
  var aggregates = new Map();
  processes.forEach(function (p) {
    aggregates.set(p.id, aggregate(p.id));
  });

  /* Process table, inspector, timeline state */
  var tableHead = document.querySelector("[data-process-head]");
  var tableBody = document.querySelector("[data-process-body]");
  var processNote = document.querySelector("[data-process-note]");
  var sortSelect = document.querySelector("[data-sort]");
  var modeButtons = Array.prototype.slice.call(document.querySelectorAll(".segmented [data-mode]"));
  var inspector = document.querySelector("[data-inspector]");
  var mode = "sample";
  var sortKey = "cpu";
  var index = 0;
  var selectedProcess = null;

  function processCell(p, extra, id) {
    var label = nameOf(id);
    return (
      "<td><span class=\"procName\"><b>Process " +
      id +
      "</b><span>" +
      esc(label.name) +
      "</span><small>" +
      esc(label.role) +
      " · " +
      esc(extra) +
      "</small></span></td>"
    );
  }

  function sparkSvg(id, column, color) {
    var maxV = 1;
    var rawRuns = [];
    var current = [];
    var prev = null;
    samples.forEach(function (s) {
      var row = s.rowById.get(id);
      var raw = row ? row[column] : null;
      var value = raw == null ? null : column === 1 ? raw / 100 : raw;
      if (value == null) {
        if (current.length) rawRuns.push(current);
        current = [];
      } else {
        if (!(prev && prev.b === s.a) && current.length) {
          rawRuns.push(current);
          current = [];
        }
        current.push({ s: s, v: value });
        if (value > maxV) maxV = value;
      }
      prev = s;
    });
    if (current.length) rawRuns.push(current);
    var polylines = rawRuns
      .map(function (run) {
        var chunks = [];
        run.forEach(function (o) {
          var x1 = (o.s.a / duration) * 1000;
          var x2 = (o.s.b / duration) * 1000;
          var y = 68 - (o.v / maxV) * 58;
          chunks.push(
            x1.toFixed(2) + "," + y.toFixed(2) + " " + x2.toFixed(2) + "," + y.toFixed(2),
          );
        });
        return (
          '<polyline points="' +
          chunks.join(" ") +
          '" fill="none" stroke="' +
          color +
          '" stroke-width="1.6" vector-effect="non-scaling-stroke"/>'
        );
      })
      .join("");
    return '<svg viewBox="0 0 1000 76" preserveAspectRatio="none" aria-hidden="true">' + polylines + "</svg>";
  }

  function renderInspector(id) {
    if (!inspector) return;
    var p = byId.get(id);
    var a = aggregates.get(id);
    if (!p || !a) {
      inspector.hidden = true;
      inspector.innerHTML = "";
      return;
    }
    var label = nameOf(id);
    inspector.hidden = false;
    inspector.innerHTML =
      '<div class="inspectorHead"><div><h3>Process ' +
      id +
      " · " +
      esc(label.name) +
      "</h3><span>" +
      esc(label.role) +
      " · " +
      esc(relationText(p)) +
      " · parent " +
      (p.parentId == null ? "none" : p.parentId) +
      '</span></div><button class="btn btn-sm" type="button" data-close-inspector>Close process</button></div>' +
      '<dl class="inspectorPairs">' +
      "<div><dt>Observed</dt><dd>" +
      a.observed +
      " of " +
      a.total +
      " samples</dd></div>" +
      "<div><dt>First seen</dt><dd>" +
      (a.firstSample ? secLabel(a.firstSample.a) : "-") +
      "</dd></div>" +
      "<div><dt>Last seen</dt><dd>" +
      (a.lastSample ? secLabel(a.lastSample.b) : "-") +
      "</dd></div>" +
      "<div><dt>Peak CPU</dt><dd>" +
      pct(a.peakCpu) +
      "</dd></div>" +
      "<div><dt>Peak private</dt><dd>" +
      (a.peakPriv == null ? "-" : a.peakPriv.toLocaleString("en-US") + " MiB") +
      "</dd></div>" +
      "<div><dt>Private change</dt><dd>" +
      (a.delta == null ? "-" : signed(a.delta) + " MiB") +
      "</dd></div>" +
      "</dl>" +
      '<div class="chartsGrid">' +
      '<div class="spark"><div class="sparkLabel"><span>CPU of process ' +
      id +
      "</span><span>" +
      pct(a.peakCpu) +
      " peak</span></div>" +
      sparkSvg(id, 1, "var(--chart)") +
      "</div>" +
      '<div class="spark"><div class="sparkLabel"><span>Private memory, MiB</span><span>' +
      (a.peakPriv == null ? "-" : a.peakPriv.toLocaleString("en-US") + " MiB peak") +
      "</span></div>" +
      sparkSvg(id, 2, "var(--mid)") +
      "</div>" +
      "</div>";
    var close = inspector.querySelector("[data-close-inspector]");
    if (close) {
      close.addEventListener("click", function () {
        selectedProcess = null;
        inspector.hidden = true;
        inspector.innerHTML = "";
        tableBody.querySelectorAll("tr.selected").forEach(function (tr) {
          tr.classList.remove("selected");
        });
      });
    }
  }

  function bindRowEvents() {
    tableBody.querySelectorAll("tr[data-process-id]").forEach(function (tr) {
      var id = Number(tr.getAttribute("data-process-id"));
      tr.addEventListener("click", function () {
        selectedProcess = id;
        tableBody.querySelectorAll("tr[data-process-id]").forEach(function (other) {
          other.classList.toggle("selected", Number(other.getAttribute("data-process-id")) === id);
        });
        renderInspector(id);
      });
      tr.addEventListener("keydown", function (event) {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          tr.click();
        }
      });
    });
  }

  function renderTable() {
    if (!tableHead || !tableBody) return;
    if (mode === "sample") {
      var s = samples[index];
      var rows = s.rows.slice();
      rows.sort(function (a, b) {
        if (sortKey === "id") return a[0] - b[0];
        var col = sortKey === "cpu" ? 1 : sortKey === "private" ? 2 : 3;
        return (b[col] == null ? -1 : b[col]) - (a[col] == null ? -1 : a[col]);
      });
      tableHead.innerHTML =
        '<tr><th scope="col">Process</th><th scope="col">CPU</th><th scope="col">Private, MiB</th><th scope="col">Working set, MiB</th><th scope="col">Read, KiB</th><th scope="col">Write, KiB</th></tr>';
      var html = rows
        .map(function (r) {
          var id = r[0];
          var p = byId.get(id);
          var cls = selectedProcess === id ? ' class="selected"' : "";
          return (
            '<tr tabindex="0" data-process-id="' +
            id +
            '"' +
            cls +
            ' aria-label="Inspect process ' +
            id +
            '">' +
            processCell(p, relationText(p), id) +
            "<td>" +
            pct(r[1] == null ? null : r[1] / 100) +
            "</td><td>" +
            num(r[2]) +
            "</td><td>" +
            num(r[3]) +
            "</td><td>" +
            num(r[4]) +
            "</td><td>" +
            num(r[5]) +
            "</td></tr>"
          );
        })
        .join("");
      tableBody.innerHTML =
        html ||
        '<tr><td colspan="6" class="emptyRow">No process rows in this sample</td></tr>';
      if (processNote) {
        processNote.textContent =
          "Showing processes present in the selected sample (" +
          interval(s.a, s.b) +
          "). Select a row to inspect the process, or switch to Whole recording.";
      }
    } else {
      var list = processes.map(function (p) {
        return { p: p, a: aggregates.get(p.id) };
      });
      list.sort(function (x, y) {
        if (sortKey === "id") return x.p.id - y.p.id;
        var key = sortKey === "cpu" ? "peakCpu" : sortKey === "private" ? "peakPriv" : "peakWork";
        var xv = x.a[key] == null ? -1 : x.a[key];
        var yv = y.a[key] == null ? -1 : y.a[key];
        return yv - xv;
      });
      tableHead.innerHTML =
        '<tr><th scope="col">Process</th><th scope="col">Visible</th><th scope="col">Observed</th><th scope="col">Peak CPU</th><th scope="col">Peak private, MiB</th><th scope="col">Private change, MiB</th><th scope="col">Peak working set, MiB</th></tr>';
      tableBody.innerHTML = list
        .map(function (item) {
          var p = item.p;
          var a = item.a;
          var cls = selectedProcess === p.id ? ' class="selected"' : "";
          var visible = a.segments.length
            ? a.segments
                .map(function (seg) {
                  return secOf(seg.start) + " to " + secOf(seg.end) + " s";
                })
                .join(", ")
            : "not observed";
          return (
            '<tr tabindex="0" data-process-id="' +
            p.id +
            '"' +
            cls +
            ' aria-label="Inspect process ' +
            p.id +
            '">' +
            processCell(p, relationText(p), p.id) +
            "<td>" +
            esc(visible) +
            "</td><td>" +
            a.observed +
            " / " +
            a.total +
            "</td><td>" +
            pct(a.peakCpu) +
            "</td><td>" +
            num(a.peakPriv) +
            "</td><td>" +
            signed(a.delta) +
            "</td><td>" +
            num(a.peakWork) +
            "</td></tr>"
          );
        })
        .join("");
      if (processNote) {
        processNote.textContent =
          "Whole recording summary across " +
          samples.length +
          " samples" +
          (gaps.length ? " with " + gaps.length + " gap" + (gaps.length > 1 ? "s" : "") : "") +
          ". Private change is the last observed reading minus the first.";
      }
    }
    bindRowEvents();
  }

  function renderSelection() {
    var s = samples[index];
    if (scrubber) scrubber.value = String(index);
    if (plot) {
      plot.setAttribute("aria-valuenow", String(index));
      plot.setAttribute(
        "aria-valuetext",
        "Sample " +
          (index + 1) +
          " of " +
          samples.length +
          ", " +
          interval(s.a, s.b) +
          ", system CPU " +
          pct(s.cpu),
      );
    }
    if (cursor) {
      cursor.style.left = (((s.a + s.b) / 2 / duration) * 100).toFixed(3) + "%";
    }
    if (cursorLabel) cursorLabel.textContent = secOf(s.a) + " s";
    if (valCpu) valCpu.textContent = pct(s.cpu);
    if (valMem) {
      valMem.textContent = s.available == null ? "-" : s.available.toLocaleString("en-US") + " MiB";
    }
    if (valCom) valCom.textContent = pct(s.commit);
    if (sampleLabel) {
      sampleLabel.textContent =
        "Sample " + (index + 1) + " of " + samples.length + " · " + interval(s.a, s.b);
    }
    if (nowEl) {
      nowEl.textContent =
        "Selected " +
        interval(s.a, s.b) +
        " · system CPU " +
        pct(s.cpu) +
        " · available " +
        (s.available == null ? "-" : s.available.toLocaleString("en-US") + " MiB") +
        " · commit " +
        pct(s.commit) +
        " · processes present: " +
        s.rows.length;
    }
    presenceRows.forEach(function (row, id) {
      row.classList.toggle("active", s.rowById.has(id));
    });
    var prevBtn = document.querySelector('[data-step="-1"]');
    var nextBtn = document.querySelector('[data-step="1"]');
    if (prevBtn) prevBtn.disabled = index === 0;
    if (nextBtn) nextBtn.disabled = index === samples.length - 1;
    if (mode === "sample") renderTable();
  }

  const play = document.querySelector("[data-play]");
  const playNote = document.querySelector("[data-play-note]");
  let timer = null;

  function pause(message = "") {
    clearTimeout(timer);
    timer = null;
    play.textContent = index === samples.length - 1 ? "Replay" : "Play";
    playNote.textContent = message;
  }

  function scheduleSample() {
    const current = samples[index];
    timer = setTimeout(() => {
      const gap = samples[index + 1].a - current.b;
      index++;
      renderSelection();
      if (gap > 0) playNote.textContent = "Skipped " + secOf(gap) + " s of missing data";
      if (index === samples.length - 1) pause("Recording finished");
      else scheduleSample();
    }, current.b - current.a);
  }

  if (tableBody) {
    for (const type of ["focusin", "pointerdown"]) {
      tableBody.addEventListener(type, () => {
        if (timer !== null && mode === "sample") pause();
      });
    }
  }

  play.addEventListener("click", () => {
    if (timer !== null) return pause();
    if (index === samples.length - 1) setIndex(0);
    play.textContent = "Pause";
    playNote.textContent = "";
    scheduleSample();
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && timer !== null) pause();
  });

  function setIndex(next) {
    var clamped = Math.max(0, Math.min(samples.length - 1, next));
    index = clamped;
    pause();
    renderSelection();
  }

  function indexForTime(t) {
    var best = 0;
    var bestDist = Infinity;
    for (var i = 0; i < samples.length; i++) {
      var s = samples[i];
      var dist = t < s.a ? s.a - t : t > s.b ? t - s.b : 0;
      if (dist < bestDist) {
        bestDist = dist;
        best = i;
      }
    }
    return best;
  }

  if (plot) {
    if (scrubber) {
      scrubber.min = "0";
      scrubber.max = String(samples.length - 1);
    }
    var dragging = false;
    function pick(clientX) {
      var rect = plot.getBoundingClientRect();
      if (!rect.width) return;
      var frac = (clientX - rect.left) / rect.width;
      frac = Math.max(0, Math.min(0.999999, frac));
      setIndex(indexForTime(frac * duration));
    }
    plot.addEventListener("pointerdown", function (event) {
      dragging = true;
      try {
        plot.setPointerCapture(event.pointerId);
      } catch (e) {}
      pick(event.clientX);
    });
    plot.addEventListener("pointermove", function (event) {
      if (dragging || (event.pointerType === "mouse" && timer === null)) pick(event.clientX);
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
        setIndex(samples.length - 1);
      } else if (event.key === "PageUp") {
        event.preventDefault();
        setIndex(index - 10);
      } else if (event.key === "PageDown") {
        event.preventDefault();
        setIndex(index + 10);
      }
    });
  }
  if (scrubber) {
    scrubber.addEventListener("input", function () {
      setIndex(Number(scrubber.value));
    });
  }
  Array.prototype.slice.call(document.querySelectorAll("[data-step]")).forEach(function (button) {
    button.addEventListener("click", function () {
      setIndex(index + Number(button.getAttribute("data-step")));
    });
  });
  var jumpPeak = document.querySelector('[data-jump="peak"]');
  if (jumpPeak) {
    jumpPeak.addEventListener("click", function () {
      setIndex(indexForTime(peakSample.a));
    });
  }
  var jumpGap = document.querySelector('[data-jump="gap"]');
  if (jumpGap) {
    if (!gaps.length) {
      jumpGap.hidden = true;
    } else {
      jumpGap.hidden = false;
      jumpGap.addEventListener("click", function () {
        var gapStart = gaps[0][0];
        var best = 0;
        for (var i = 0; i < samples.length; i++) {
          if (samples[i].b <= gapStart) best = i;
        }
        setIndex(best);
      });
    }
  }
  modeButtons.forEach(function (button) {
    button.addEventListener("click", function () {
      mode = button.getAttribute("data-mode");
      modeButtons.forEach(function (other) {
        other.setAttribute("aria-pressed", String(other === button));
      });
      renderTable();
    });
  });
  if (sortSelect) {
    sortSelect.addEventListener("change", function () {
      sortKey = sortSelect.value;
      renderTable();
    });
  }

  /* Question flow */
  var form = document.getElementById("answer-form");
  var result = document.querySelector("[data-result]");
  var hint = document.querySelector("[data-hint]");
  var hintToggle = document.querySelector("[data-hint-toggle]");

  function setResult(state, title, text) {
    if (!result) return;
    result.setAttribute("data-result", state);
    result.innerHTML = "";
    var strong = document.createElement("strong");
    strong.textContent = title;
    var p = document.createElement("p");
    p.textContent = text;
    result.appendChild(strong);
    result.appendChild(p);
  }

  if (form) {
    form.addEventListener("submit", function (event) {
      event.preventDefault();
      var answers = {};
      var complete = true;
      config.parts.forEach(function (part) {
        var checked = form.querySelector('input[name="' + part.id + '"]:checked');
        if (checked) answers[part.id] = checked.value;
        else complete = false;
      });
      if (!complete) {
        setResult("incomplete", "Choose an answer first", "Pick one option for each part before checking.");
        return;
      }
      var correct = config.parts.every(function (part) {
        return answers[part.id] === config.correct[part.id];
      });
      if (correct) setResult("correct", "Correct", config.explanation);
      else setResult("wrong", "Not quite", config.wrong);
    });
    form.querySelectorAll('input[type="radio"]').forEach(function (input) {
      input.addEventListener("change", function () {
        if (result && result.getAttribute("data-result") !== "idle") {
          result.setAttribute("data-result", "idle");
          result.innerHTML = "";
        }
      });
    });
  }
  if (hint && hintToggle) {
    hintToggle.addEventListener("click", function () {
      var open = hintToggle.getAttribute("aria-expanded") !== "true";
      hintToggle.setAttribute("aria-expanded", String(open));
      hintToggle.textContent = open ? "Hide hint" : "Show hint";
      hint.classList.toggle("open", open);
      hint.setAttribute("aria-hidden", String(!open));
    });
  }

  /* Initial paint */
  renderSelection();
  pause();
})();
