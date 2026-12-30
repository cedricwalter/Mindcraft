mod core;
mod mm;
mod theme;
mod ui;

use crate::core::{Command, LayoutMode, MindMapDoc, TopicId};
use eframe::egui::{self, Color32, CornerRadius, FontId, Key, Pos2, Rect, Stroke, Vec2};
use egui::epaint::CubicBezierShape;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default())
            .with_title("MindCraft"),
        ..Default::default()
    };
    eframe::run_native(
        "MindCraft",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let mut app = MindCraftApp::default();
            if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
                let size = [icon.width as usize, icon.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                app.logo = Some(cc.egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
            }
            Ok(Box::new(app))
        }),
    )
}

const ICON: &[u8] = include_bytes!("../assets/icon.png");

struct Camera2D {
    pan: Vec2,
    zoom: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera2D {
    fn world_to_screen(&self, world: [f32; 2], center: Pos2) -> Pos2 {
        Pos2::new(
            center.x + (world[0] + self.pan.x) * self.zoom,
            center.y + (world[1] + self.pan.y) * self.zoom,
        )
    }
}

struct MindCraftApp {
    doc: MindMapDoc,
    camera: Camera2D,
    editing_topic: Option<TopicId>,
    edit_buffer: String,
    focus_edit_next_frame: bool,
    status_msg: String,
    logo: Option<egui::TextureHandle>,
}

impl Default for MindCraftApp {
    fn default() -> Self {
        Self {
            doc: MindMapDoc::new(),
            camera: Camera2D::default(),
            editing_topic: None,
            edit_buffer: String::new(),
            focus_edit_next_frame: false,
            logo: None,
            status_msg: "Ready • Tab: Child | Enter: Sibling | F2: Rename | Drag: Pan | Scroll: Zoom"
                .into(),
        }
    }
}

impl MindCraftApp {
    fn start_editing(&mut self, id: TopicId) {
        if let Some(topic) = self.doc.topics.get(id) {
            self.editing_topic = Some(id);
            self.edit_buffer = topic.text.clone();
            self.focus_edit_next_frame = true;
        }
    }

    fn commit_edit(&mut self) {
        if let Some(id) = self.editing_topic.take() {
            let trimmed = self.edit_buffer.trim();
            if !trimmed.is_empty() {
                self.doc.execute(Command::RenameTopic {
                    id,
                    text: trimmed.to_string(),
                });
            }
        }
    }

    fn import_mm(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("FreeMind / MindManager map", &["mm"])
            .pick_file()
        else {
            return;
        };
        let result = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|xml| mm::import(&xml));
        match result {
            Ok(imported) => {
                self.doc = imported.doc;
                self.editing_topic = None;
                self.camera = Camera2D::default();
                self.status_msg = format!("Imported {}", path.display());
                if imported.skipped > 0 {
                    self.status_msg.push_str(&format!(
                        " ({} unsupported elements skipped)",
                        imported.skipped
                    ));
                }
            }
            Err(e) => self.status_msg = format!("Import failed: {e}"),
        }
    }

    fn export_mm(&mut self) {
        self.commit_edit();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("FreeMind / MindManager map", &["mm"])
            .set_file_name("mindmap.mm")
            .save_file()
        else {
            return;
        };
        self.status_msg = match std::fs::write(&path, mm::export(&self.doc)) {
            Ok(()) => format!("Exported {}", path.display()),
            Err(e) => format!("Export failed: {e}"),
        };
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.editing_topic.is_some() || ctx.wants_keyboard_input() {
            return;
        }

        ctx.input(|i| {
            // Undo / Redo
            if i.modifiers.command && i.key_pressed(Key::Z) {
                if i.modifiers.shift {
                    self.doc.redo();
                } else {
                    self.doc.undo();
                }
                return;
            }
            if i.modifiers.command && i.key_pressed(Key::Y) {
                self.doc.redo();
                return;
            }

            let Some(sel) = self.doc.selected else {
                return;
            };

            if i.key_pressed(Key::Tab) {
                if let Some(new_id) = self.doc.execute(Command::AddChild {
                    parent: sel,
                    text: "Subtopic".into(),
                }) {
                    self.start_editing(new_id);
                }
            } else if i.key_pressed(Key::Enter) {
                if let Some(new_id) = self.doc.execute(Command::AddSibling {
                    target: sel,
                    text: "Topic".into(),
                }) {
                    self.start_editing(new_id);
                }
            } else if i.key_pressed(Key::F2) {
                self.start_editing(sel);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                self.doc.execute(Command::DeleteTopic { id: sel });
            } else if i.key_pressed(Key::Space) {
                self.doc.execute(Command::ToggleCollapse { id: sel });
            }
        });
    }
}

impl eframe::App for MindCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);

        self.chrome(ctx);

        // Right Topic Inspector Panel
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(280.0)
            .frame(egui::Frame::new().fill(theme::CARD).inner_margin(14))
            .show(ctx, |ui| {
                ui.strong("Topic");
                ui.separator();

                let Some(sel_id) = self.doc.selected else {
                    ui.label("Select a topic to inspect.");
                    return;
                };
                let Some(topic) = self.doc.topics.get(sel_id).cloned() else {
                    return;
                };

                ui.colored_label(theme::TEXT_DIM, "TITLE");
                let mut title = topic.text.clone();
                if ui.text_edit_singleline(&mut title).changed() {
                    self.doc.execute(Command::RenameTopic {
                        id: sel_id,
                        text: title,
                    });
                }

                ui.add_space(10.0);
                ui.colored_label(theme::TEXT_DIM, "PRIORITY");
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(topic.priority.is_none(), "None").clicked() {
                        self.doc.execute(Command::SetPriority {
                            id: sel_id,
                            priority: None,
                        });
                    }
                    for p in 1..=5 {
                        if ui
                            .selectable_label(topic.priority == Some(p), format!("P{}", p))
                            .clicked()
                        {
                            self.doc.execute(Command::SetPriority {
                                id: sel_id,
                                priority: Some(p),
                            });
                        }
                    }
                });

                ui.add_space(10.0);
                ui.colored_label(theme::TEXT_DIM, "TASK PROGRESS");
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(topic.progress.is_none(), "None").clicked() {
                        self.doc.execute(Command::SetProgress {
                            id: sel_id,
                            progress: None,
                        });
                    }
                    for pct in [0, 25, 50, 75, 100] {
                        if ui
                            .selectable_label(topic.progress == Some(pct), format!("{}%", pct))
                            .clicked()
                        {
                            self.doc.execute(Command::SetProgress {
                                id: sel_id,
                                progress: Some(pct),
                            });
                        }
                    }
                });

                ui.add_space(10.0);
                ui.colored_label(theme::TEXT_DIM, "TOPIC NOTES");
                let mut notes = topic.notes.clone();
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut notes)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    self.doc.execute(Command::SetNotes {
                        id: sel_id,
                        notes,
                    });
                }
            });

        // Central Infinite Canvas
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            let (response, painter) =
                ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
            let rect = response.rect;
            let center = rect.center();

            // Background dot grid
            painter.rect_filled(rect, 0.0, theme::CANVAS);
            let grid_step = 32.0 * self.camera.zoom;
            if grid_step > 8.0 {
                let offset_x = (center.x + self.camera.pan.x * self.camera.zoom) % grid_step;
                let offset_y = (center.y + self.camera.pan.y * self.camera.zoom) % grid_step;
                let mut x = rect.left() + offset_x;
                while x < rect.right() {
                    let mut y = rect.top() + offset_y;
                    while y < rect.bottom() {
                        painter.circle_filled(
                            Pos2::new(x, y),
                            1.2,
                            theme::BORDER,
                        );
                        y += grid_step;
                    }
                    x += grid_step;
                }
            }

            // Pan & Zoom
            if response.dragged_by(egui::PointerButton::Primary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                self.camera.pan += response.drag_delta() / self.camera.zoom;
            }
            if response.hovered() {
                let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    let zoom_factor = (scroll * 0.0015).exp();
                    self.camera.zoom = (self.camera.zoom * zoom_factor).clamp(0.25, 2.5);
                }
            }

            // Collect visible nodes via DFS
            let mut visible_nodes = Vec::new();
            let mut stack = vec![self.doc.root];
            while let Some(id) = stack.pop() {
                visible_nodes.push(id);
                if let Some(t) = self.doc.topics.get(id) {
                    if !t.collapsed {
                        for &c in t.children.iter().rev() {
                            stack.push(c);
                        }
                    }
                }
            }

            // 1. Draw Cubic Bézier Branches
            for &id in &visible_nodes {
                let topic = &self.doc.topics[id];
                let Some(parent_id) = topic.parent else {
                    continue;
                };
                let parent = &self.doc.topics[parent_id];

                let p_screen = self.camera.world_to_screen(parent.pos, center);
                let c_screen = self.camera.world_to_screen(topic.pos, center);
                let dir = if topic.pos[0] >= parent.pos[0] { 1.0 } else { -1.0 };

                let start = Pos2::new(
                    p_screen.x + dir * (parent.size[0] * 0.5 * self.camera.zoom),
                    p_screen.y,
                );
                let end = Pos2::new(
                    c_screen.x - dir * (topic.size[0] * 0.5 * self.camera.zoom),
                    c_screen.y,
                );
                let ctrl_offset = (end.x - start.x).abs() * 0.45;
                let ctrl1 = Pos2::new(start.x + dir * ctrl_offset, start.y);
                let ctrl2 = Pos2::new(end.x - dir * ctrl_offset, end.y);

                let stroke_w = if parent_id == self.doc.root { 3.0 } else { 2.0 } * self.camera.zoom;
                let branch_color =
                    Color32::from_rgb(topic.color[0], topic.color[1], topic.color[2]);

                painter.add(CubicBezierShape::from_points_stroke(
                    [start, ctrl1, ctrl2, end],
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(stroke_w, branch_color),
                ));
            }

            // 2. Draw Topic Nodes & Handle Clicks
            let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
            let clicked = response.clicked();
            let double_clicked = response.double_clicked();
            let mut hit_any_node = false;

            for &id in &visible_nodes {
                let topic = &self.doc.topics[id];
                let screen_center = self.camera.world_to_screen(topic.pos, center);
                let screen_size = Vec2::new(
                    topic.size[0] * self.camera.zoom,
                    topic.size[1] * self.camera.zoom,
                );
                let node_rect = Rect::from_center_size(screen_center, screen_size);

                let is_root = id == self.doc.root;
                let is_selected = self.doc.selected == Some(id);
                let accent = Color32::from_rgb(topic.color[0], topic.color[1], topic.color[2]);

                let fill = if is_root {
                    theme::ACCENT
                } else {
                    theme::CARD
                };
                let border = if is_selected {
                    Stroke::new(2.5, theme::TEXT)
                } else {
                    Stroke::new(1.5, accent)
                };

                painter.rect(
                    node_rect,
                    CornerRadius::same((8.0 * self.camera.zoom) as u8),
                    fill,
                    border,
                    egui::StrokeKind::Inside,
                );

                // Topic Text (unless inline-editing this node)
                if self.editing_topic != Some(id) {
                    let mut label = String::new();
                    if let Some(p) = topic.priority {
                        label.push_str(&format!("[P{}] ", p));
                    }
                    if let Some(pct) = topic.progress {
                        label.push_str(&format!("[{}%] ", pct));
                    }
                    label.push_str(&topic.text);

                    let text_color = if is_root {
                        Color32::WHITE
                    } else {
                        theme::TEXT
                    };
                    let font_size = (if is_root { 15.0 } else { 13.0 }) * self.camera.zoom;
                    painter.text(
                        screen_center,
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(font_size),
                        text_color,
                    );
                }

                // Collapse indicator pill if topic has children
                if !topic.children.is_empty() {
                    let dir = if topic.pos[0] >= 0.0 { 1.0 } else { -1.0 };
                    let pill_pos = Pos2::new(
                        screen_center.x + dir * (screen_size.x * 0.5 + 8.0 * self.camera.zoom),
                        screen_center.y,
                    );
                    painter.circle(
                        pill_pos,
                        7.0 * self.camera.zoom,
                        theme::CARD,
                        Stroke::new(1.5, accent),
                    );
                    let symbol = if topic.collapsed { "+" } else { "-" };
                    painter.text(
                        pill_pos,
                        egui::Align2::CENTER_CENTER,
                        symbol,
                        FontId::monospace(10.0 * self.camera.zoom),
                        accent,
                    );
                }

                // Hit testing
                if let Some(pos) = pointer_pos {
                    if node_rect.contains(pos) {
                        hit_any_node = true;
                        if clicked {
                            self.commit_edit();
                            self.doc.selected = Some(id);
                        }
                        if double_clicked {
                            self.start_editing(id);
                        }
                    }
                }
            }

            if clicked && !hit_any_node {
                self.commit_edit();
                self.doc.selected = None;
            }

            // 3. Inline Text Editor Overlay
            if let Some(edit_id) = self.editing_topic {
                if let Some(topic) = self.doc.topics.get(edit_id) {
                    let screen_center = self.camera.world_to_screen(topic.pos, center);
                    let edit_rect = Rect::from_center_size(
                        screen_center,
                        Vec2::new(topic.size[0].max(140.0), topic.size[1].max(30.0)),
                    );
                    let resp = ui.put(
                        edit_rect,
                        egui::TextEdit::singleline(&mut self.edit_buffer),
                    );
                    if self.focus_edit_next_frame {
                        resp.request_focus();
                        self.focus_edit_next_frame = false;
                    }
                    if resp.lost_focus() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                        self.commit_edit();
                    } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.editing_topic = None;
                    }
                }
            }
        });
    }
}
