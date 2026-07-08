Email Compressor — Tauri Desktop App
=====================================

AUTHOR
  Christian Figueroa

PURPOSE
  Takes a folder of JPG/JPEG stills and compresses the whole collection
  so the total output fits under a user-set email size target in MB.
  Exports compressed copies into SOURCE_FOLDER/compressed.

FEATURES
  - Drag-and-drop or click-to-choose a folder of JPGs.
  - Set a total target size in MB.
  - Two presets:
      Email attachments: starts at quality 88, max 2400px long edge.
      Inline email body: starts at quality 75, max 1600px long edge.
  - Iteratively reduces quality first, then dimensions if needed.
  - Exports to SOURCE_FOLDER/compressed (clears previous run).
  - Keeps original filenames.
  - Shows image count, original size, compressed size, final quality, final dimension.

USAGE
  1. Run the app.
  2. Drop a folder of JPGs onto the drop area, or click to choose.
  3. Set target size in MB and pick a preset.
  4. Click Compress.
  5. Click Open output folder to view results.

INSTALL / RUN
  Prerequisites:
    - Rust + cargo (https://rustup.rs)
    - Node.js 18+
    - Tauri CLI v2 and plugins (installed via npm)

  First run:
    cd email-compressor-tauri
    npm install
    npm run dev

  Build for production:
    npm run build

NOTES
  - dragDropEnabled is set to false in tauri.conf.json.
    This is required for macOS drag-and-drop to work via the native webview API.
  - dialog:allow-open capability is required for the folder picker.
  - Compressed folder is always cleared before each run.
  - If the target cannot be reached, the best-effort result is still exported.
