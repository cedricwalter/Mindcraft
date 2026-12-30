# MindCraft — Rust MindManager Clone

A pure-Rust mind mapping application built with `eframe` and `egui`, following ArtCraft's command-driven architecture.

## How to Run

1. Ensure you have Rust installed (`https://rustup.rs/`).
2. Open a terminal in this directory and run:
   ```bash
   cargo run --release
   ```

## Controls & Shortcuts

- **Tab**: Add a child subtopic to the selected topic
- **Enter**: Add a sibling topic
- **F2** or **Double-Click**: Rename topic inline
- **Space**: Collapse or expand a branch
- **Delete / Backspace**: Delete selected topic
- **Ctrl+Z / Ctrl+Y**: Undo / Redo
- **Left/Middle Drag**: Pan around the infinite canvas
- **Mouse Wheel**: Zoom in and out
- **File > Import .mm / Export .mm**: Exchange maps in FreeMind format (not MindManager's native `.mmap`)
- **Right Panel**: Edit topic title, priority (`P1`–`P5`), task progress (`0%`–`100%`), and notes
