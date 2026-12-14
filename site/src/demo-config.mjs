// Static copy and answer keys for the three public demos.
// The report data itself lives in site/demos/data/*.mnemis.json and is generated
// deterministically by site/generate-demos.mjs.
export const demos = [
  {
    slug: "build-spike",
    fixture: "build-spike.mnemis.json",
    title: "The spike that left",
    shortTitle: "Temporary CPU spike",
    tagline: "60 s, two build runs, one spike between about 20 s and 32 s",
    meta: "60 s · 60 samples · 0 gaps",
    metaDescription:
      "Interactive Mnemis demo: a 60 second synthetic recording with two build runs, a temporary CPU spike, and a process that exits before the end",
    question:
      "Two build runs appear in this 60 second recording. Which run caused the CPU spike, and is that run still visible at the end?",
    parts: [
      {
        id: "answer",
        legend: "Choose one answer",
        options: [
          {
            value: "run1-gone",
            label: "Build run 1 caused the spike, and it is gone from the final sample",
          },
          {
            value: "run1-visible",
            label: "Build run 1 caused the spike, and it is still visible at the end",
          },
          {
            value: "run2-gone",
            label: "Build run 2 caused the spike, and it is gone from the final sample",
          },
          {
            value: "run2-visible",
            label: "Build run 2 caused the spike, and it is still visible at the end",
          },
        ],
      },
    ],
    correct: { answer: "run1-gone" },
    hint: "Compare the two runner.exe instances by process number. Process 1 and its observed child, process 2, line up with the CPU spike from 20 s to 32 s. Scrub to the last sample and check which processes are still listed there.",
    explanation:
      "Correct. Build run 1 (process 1) and its child worker.exe (process 2) account for the spike from 20 s to 32 s. Both are absent from the sample at 32 s onward, so run 1 is no longer visible at the end. Build run 2 (process 3) stays visible throughout and never crosses the spike.",
    wrong:
      "Not quite. The spike between 20 s and 32 s lines up with one run and its observed child. Check the process numbers at a spike sample, then scrub to the last sample to see which run is still present.",
    headlineMetric: "peakCpu",
    labels: {
      1: { name: "runner.exe", role: "Build run 1" },
      2: { name: "worker.exe", role: "Child of run 1" },
      3: { name: "runner.exe", role: "Build run 2" },
      4: { name: "preview.exe", role: "Preview" },
    },
    limitations: [
      "Synthetic data: this recording is a deterministic dataset in Mnemis report format v1, not a real recording.",
      "One second polling: a process that starts and exits between samples can be missed entirely.",
      "Only processes while running: Mnemis records while the recorder is running, and only processes in the current Windows session with accessible counters.",
      "Disappeared means absent from a complete process list by the end of the interval. The exact exit time is unknown.",
      "A single observation shows that an instance existed, but a rate needs at least two observations.",
      "Comparisons of labeled runs are skipped when CPU coverage falls below 80%, and a gap resets sustained-load timers.",
    ],
  },
  {
    slug: "memory-growth",
    fixture: "memory-growth.mnemis.json",
    title: "When memory climbs",
    shortTitle: "Private memory growth",
    tagline: "120 s, one process grows while available RAM falls to 182 MiB",
    meta: "120 s · 120 samples · 0 gaps",
    metaDescription:
      "Interactive Mnemis demo: a 120 second synthetic recording where one process grows in private memory while available RAM falls near 180 MiB",
    question:
      "One process grew most in private memory while available RAM fell close to 180 MiB. Which process grew most, and does that prove a memory leak?",
    parts: [
      {
        id: "which",
        legend: "Which process grew most in private memory?",
        options: [
          { value: "p1", label: "Process 1 (atlas.exe)" },
          { value: "p2", label: "Process 2 (sync.exe)" },
          { value: "p3", label: "Process 3 (editor.exe)" },
          { value: "p4", label: "Process 4 (service.exe)" },
        ],
      },
      {
        id: "leak",
        legend: "Does that growth prove a memory leak?",
        options: [
          { value: "yes-steady", label: "Yes, a steady rise proves a leak" },
          { value: "no-2min", label: "No, a 2-minute rise does not prove a leak" },
          { value: "yes-ram", label: "Yes, because available RAM fell near 180 MiB" },
          { value: "no-cpu", label: "No, because process 1 used very little CPU" },
        ],
      },
    ],
    correct: { which: "p1", leak: "no-2min" },
    hint: "Scrub to the first and last samples and compare private memory for each process, or switch the process table to Whole recording. Then ask whether 120 seconds of rising memory is enough to call it a leak.",
    explanation:
      "Correct. Process 1 (atlas.exe) grew from about 420 MiB to 1,180 MiB of private memory while available RAM fell to 182 MiB. That is a large rise over 120 seconds, but a 2-minute rise does not prove a leak: memory may still be released, and Mnemis cannot establish a leak or disk latency from these readings alone. Longer sessions and the 30-minute buffer budget remain unverified.",
    wrong:
      "Not quite. Compare private memory across the whole recording, then think about what a 2-minute observation can prove about a leak.",
    headlineMetric: "minAvailable",
    labels: {
      1: { name: "atlas.exe", role: "Process 1" },
      2: { name: "sync.exe", role: "Process 2" },
      3: { name: "editor.exe", role: "Process 3" },
      4: { name: "service.exe", role: "Process 4" },
    },
    limitations: [
      "Synthetic data: this recording is a deterministic dataset in Mnemis report format v1, not a real recording.",
      "A 2-minute rise does not prove a memory leak. Read these numbers as observations, not as a verdict on the cause.",
      "One second polling: short allocations and releases between samples are invisible.",
      "Only processes while running: Mnemis records while the recorder is running, and only processes in the current Windows session with accessible counters.",
      "Memory was measured for the first 151 s of a run before the buffer ring filled; the 30-minute buffer budget is still unverified.",
      "Available RAM near 180 MiB is low, but the reading alone does not identify which process caused the pressure.",
    ],
  },
  {
    slug: "missing-data",
    fixture: "missing-data.mnemis.json",
    title: "The thirty second gap",
    shortTitle: "Missing data",
    tagline: "90 s recording, no samples from 40 s to 70 s",
    meta: "90 s · 60 samples · 1 gap (30 s)",
    metaDescription:
      "Interactive Mnemis demo: a 90 second synthetic recording with a 30 second gap and processes observed only before and after the missing data",
    question:
      "A user reported a slowdown around 50 s. What can this recording tell you about whether the slowdown happened during the gap and which process caused it?",
    parts: [
      {
        id: "answer",
        legend: "Choose one answer",
        options: [
          {
            value: "process1",
            label: "Yes: process 1 (backup.exe) caused it before the recording lost samples",
          },
          {
            value: "process2",
            label: "Yes: process 2 (sync.exe) caused it after the gap",
          },
          {
            value: "cannot",
            label: "Cannot be determined from the data; the gap has no samples",
          },
          {
            value: "no-slowdown",
            label: "Yes: system CPU stayed low, so there was no slowdown",
          },
        ],
      },
    ],
    correct: { answer: "cannot" },
    hint: "Look at the hatched region between 40 s and 70 s: there are no samples there. Process 1 is observed only before the gap and process 2 only after it, so neither was observed during the missing 30 seconds.",
    explanation:
      "Correct. The gap from 40 s to 70 s has no samples, so the recording cannot determine whether the slowdown happened during the gap or which process caused it. Process 1 was observed only before the gap and process 2 only after it; missing data supports no conclusion about that interval.",
    wrong:
      "Not quite. Look at the hatched region from 40 s to 70 s and at when each process was actually observed. Missing samples cannot carry a conclusion.",
    headlineMetric: "peakCpu",
    labels: {
      1: { name: "backup.exe", role: "Before gap" },
      2: { name: "sync.exe", role: "After gap" },
      3: { name: "shell.exe", role: "Both sides" },
    },
    limitations: [
      "Synthetic data: this recording is a deterministic dataset in Mnemis report format v1, not a real recording.",
      "The gap from 40 s to 70 s contains no samples, so no load reading, process, or relationship can be inferred inside it.",
      "One second polling: short-lived processes can fall between samples, and a single observation is not enough to compute a rate.",
      "Only processes while running: process 1 is not observed after 40 s and process 2 is not observed before 70 s. Absence from the samples does not reveal what happened during the gap.",
      "Gaps reset sustained-load timers, and comparisons of labeled runs are skipped when CPU coverage falls below 80%.",
      "A process that is not in the process list is not proof that it was idle or stopped at an exact second.",
    ],
  },
];
