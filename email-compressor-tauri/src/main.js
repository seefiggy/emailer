/**
 * main.js
 * Drag-and-drop uses Tauri's native webview onDragDropEvent.
 * Click-to-choose uses @tauri-apps/plugin-dialog.
 * Compression is handled by the Rust backend via invoke("compress_folder").
 */

import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";

const presetDefaults = {
  attachments: 20,
  inline: 10,
};

const state = {
  sourceFolder: "",
  outputFolder: "",
};

const el = {
  dropZone:    document.getElementById("drop-zone"),
  folderPath:  document.getElementById("folder-path"),
  targetMb:    document.getElementById("target-mb"),
  preset:      document.getElementById("preset"),
  compressBtn: document.getElementById("compress-btn"),
  openBtn:     document.getElementById("open-btn"),
  status:      document.getElementById("status"),
  stats:       document.getElementById("stats"),
  statCount:   document.getElementById("stat-count"),
  statOrig:    document.getElementById("stat-original"),
  statComp:    document.getElementById("stat-compressed"),
  statQuality: document.getElementById("stat-quality"),
  statDim:     document.getElementById("stat-dim"),
};

// ── helpers ──────────────────────────────────────────────────────────────────

function setStatus(msg, tone = "") {
  el.status.textContent = msg;
  el.status.className = "status" + (tone ? " " + tone : "");
}

function setFolder(path) {
  if (!path) return;
  state.sourceFolder = path;
  state.outputFolder = path + "/compressed";
  el.folderPath.textContent = path;
  el.openBtn.disabled = false;
  setStatus("Folder ready: " + path.split("/").pop());
}

// ── native drag-drop via Tauri webview ───────────────────────────────────────
// getCurrentWebview().onDragDropEvent is the correct Tauri v2 API.
// dragDropEnabled must be false in tauri.conf.json for this to work on macOS.

getCurrentWebview().onDragDropEvent((event) => {
  const { type } = event.payload;

  if (type === "enter" || type === "over") {
    el.dropZone.classList.add("dragover");
    return;
  }

  if (type === "leave" || type === "cancelled") {
    el.dropZone.classList.remove("dragover");
    return;
  }

  if (type === "drop") {
    el.dropZone.classList.remove("dragover");

    const paths = event.payload.paths ?? [];
    console.log("[drag-drop] raw payload:", JSON.stringify(event.payload));

    if (!paths.length) {
      setStatus("Drop received but no paths found — try the folder picker.", "error");
      return;
    }

    setFolder(paths[0]);
  }
});

// ── click to choose folder ───────────────────────────────────────────────────

el.dropZone.addEventListener("click", async () => {
  try {
    const selected = await open({
      directory: true,
      multiple:  false,
      title:     "Choose a folder of JPG/JPEG stills",
    });
    if (typeof selected === "string" && selected.length > 0) {
      setFolder(selected);
    }
  } catch (err) {
    setStatus("Folder picker error: " + err, "error");
    console.error("[dialog]", err);
  }
});

// ── preset change ────────────────────────────────────────────────────────────

el.preset.addEventListener("change", () => {
  const val = presetDefaults[el.preset.value];
  if (val) el.targetMb.value = String(val);
});

// ── compress ─────────────────────────────────────────────────────────────────

el.compressBtn.addEventListener("click", async () => {
  if (!state.sourceFolder) {
    setStatus("Choose or drop a folder first.", "error");
    return;
  }

  el.compressBtn.disabled = true;
  el.stats.classList.add("hidden");
  setStatus("Compressing…");

  try {
    const result = await invoke("compress_folder", {
      sourceFolder: state.sourceFolder,
      targetMb:     Number(el.targetMb.value || 20),
      preset:       el.preset.value,
    });

    state.outputFolder = result.output_folder;
    el.openBtn.disabled = false;

    el.statCount.textContent   = result.image_count;
    el.statOrig.textContent    = result.original_total_mb;
    el.statComp.textContent    = result.compressed_total_mb;
    el.statQuality.textContent = result.final_quality + "%";
    el.statDim.textContent     = result.final_max_dimension + "px";
    el.stats.classList.remove("hidden");

    setStatus("Done!", "success");
  } catch (err) {
    setStatus("Compression failed: " + err, "error");
    console.error("[compress]", err);
  } finally {
    el.compressBtn.disabled = false;
  }
});

// ── open output folder ────────────────────────────────────────────────────────

el.openBtn.addEventListener("click", async () => {
  if (!state.outputFolder) return;
  try {
    await invoke("open_output_folder", { path: state.outputFolder });
  } catch (err) {
    setStatus("Could not open folder: " + err, "error");
  }
});
