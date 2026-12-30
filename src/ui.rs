//! Menu bar, toolbar and status bar.
use super::*;

impl MindCraftApp {
    fn add_topic(&mut self, sibling: bool) {
        let Some(sel) = self.doc.selected else { return };
        let cmd = if sibling {
            Command::AddSibling { target: sel, text: "Topic".into() }
        } else {
            Command::AddChild { parent: sel, text: "Subtopic".into() }
        };
        if let Some(id) = self.doc.execute(cmd) {
            self.start_editing(id);
        }
    }

    fn replace_doc(&mut self, doc: MindMapDoc) {
        self.doc = doc;
        self.editing_topic = None;
        self.camera = Camera2D::default();
    }

    fn open_json(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("MindCraft map", &["json"]).pick_file() else {
            return;
        };
        let loaded = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<MindMapDoc>(&s).map_err(|e| e.to_string()));
        match loaded {
            Ok(mut doc) => {
                doc.recompute_layout();
                self.replace_doc(doc);
                self.status_msg = format!("Opened {}", path.display());
            }
            Err(e) => self.status_msg = format!("Open failed: {e}"),
        }
    }

    fn save_json(&mut self) {
        self.commit_edit();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("MindCraft map", &["json"])
            .set_file_name("mindmap.mindcraft.json")
            .save_file()
        else {
            return;
        };
        let result = serde_json::to_string_pretty(&self.doc)
            .map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string()));
        self.status_msg = match result {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Save failed: {e}"),
        };
    }

    pub(super) fn chrome(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::new().fill(theme::CHROME).inner_margin(egui::Margin::symmetric(10, 6));
        egui::TopBottomPanel::top("menu").frame(frame).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                if let Some(logo) = &self.logo {
                    ui.add(egui::Image::new((logo.id(), egui::vec2(22.0, 22.0))));
                }
                ui.strong("MindCraft");
                ui.add_space(8.0);
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        ui.close_menu();
                        self.replace_doc(MindMapDoc::new());
                    }
                    if ui.button("Open…").clicked() {
                        ui.close_menu();
                        self.open_json();
                    }
                    if ui.button("Save as…").clicked() {
                        ui.close_menu();
                        self.save_json();
                    }
                    ui.separator();
                    if ui.button("Import .mm…").clicked() {
                        ui.close_menu();
                        self.import_mm();
                    }
                    if ui.button("Export .mm…").clicked() {
                        ui.close_menu();
                        self.export_mm();
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Undo").clicked() {
                        ui.close_menu();
                        self.doc.undo();
                    }
                    if ui.button("Redo").clicked() {
                        ui.close_menu();
                        self.doc.redo();
                    }
                });
                ui.menu_button("View", |ui| {
                    for (mode, name) in [(LayoutMode::Radial, "Radial map"), (LayoutMode::RightTree, "Right tree")] {
                        if ui.radio(self.doc.layout_mode == mode, name).clicked() {
                            ui.close_menu();
                            self.doc.execute(Command::SetLayoutMode(mode));
                        }
                    }
                    if ui.button("Center view").clicked() {
                        ui.close_menu();
                        self.camera = Camera2D::default();
                    }
                });
            });
        });

        egui::TopBottomPanel::top("toolbar").frame(frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("+ Subtopic").on_hover_text("Tab").clicked() {
                    self.add_topic(false);
                }
                if ui.button("+ Topic").on_hover_text("Enter").clicked() {
                    self.add_topic(true);
                }
                if ui.button("Delete").on_hover_text("Del").clicked() {
                    if let Some(id) = self.doc.selected {
                        self.doc.execute(Command::DeleteTopic { id });
                    }
                }
                ui.separator();
                if ui.button("Undo").clicked() {
                    self.doc.undo();
                }
                if ui.button("Redo").clicked() {
                    self.doc.redo();
                }
            });
        });

        egui::TopBottomPanel::bottom("status").frame(frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(theme::TEXT_DIM, &self.status_msg);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("+").clicked() {
                        self.camera.zoom = (self.camera.zoom * 1.2).min(2.5);
                    }
                    if ui.small_button(format!("{:.0}%", self.camera.zoom * 100.0)).clicked() {
                        self.camera.zoom = 1.0;
                    }
                    if ui.small_button("−").clicked() {
                        self.camera.zoom = (self.camera.zoom / 1.2).max(0.25);
                    }
                    ui.colored_label(theme::TEXT_DIM, format!("{} topics", self.doc.topics.len()));
                });
            });
        });
    }
}
