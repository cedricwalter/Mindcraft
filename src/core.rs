use serde::{Deserialize, Serialize};
use slotmap::{new_key_type, SlotMap};

new_key_type! {
    pub struct TopicId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Radial,
    RightTree,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    pub id: TopicId,
    pub parent: Option<TopicId>,
    pub children: Vec<TopicId>,
    pub text: String,
    pub notes: String,
    pub priority: Option<u8>,   // 1..=5
    pub progress: Option<u8>,   // 0, 25, 50, 75, 100
    pub collapsed: bool,
    pub color: [u8; 3],
    // Computed by the layout solver
    pub pos: [f32; 2],
    pub size: [f32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    AddChild { parent: TopicId, text: String },
    AddSibling { target: TopicId, text: String },
    RenameTopic { id: TopicId, text: String },
    DeleteTopic { id: TopicId },
    ToggleCollapse { id: TopicId },
    SetPriority { id: TopicId, priority: Option<u8> },
    SetProgress { id: TopicId, progress: Option<u8> },
    SetNotes { id: TopicId, notes: String },
    SetLayoutMode(LayoutMode),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MindMapDoc {
    pub topics: SlotMap<TopicId, Topic>,
    pub root: TopicId,
    pub selected: Option<TopicId>,
    pub layout_mode: LayoutMode,
    #[serde(skip)]
    undo_stack: Vec<String>,
    #[serde(skip)]
    redo_stack: Vec<String>,
}

const BRANCH_PALETTE: [[u8; 3]; 6] = [
    [59, 130, 246],  // Blue
    [239, 68, 68],   // Red
    [234, 179, 8],   // Amber
    [34, 197, 94],   // Green
    [168, 85, 247],  // Purple
    [6, 182, 212],   // Cyan
];

impl MindMapDoc {
    pub fn new() -> Self {
        let mut topics = SlotMap::with_key();
        let root = topics.insert_with_key(|id| Topic {
            id,
            parent: None,
            children: Vec::new(),
            text: "Central Topic".to_string(),
            notes: String::new(),
            priority: None,
            progress: None,
            collapsed: false,
            color: [30, 41, 59],
            pos: [0.0, 0.0],
            size: [150.0, 44.0],
        });

        let mut doc = Self {
            topics,
            root,
            selected: Some(root),
            layout_mode: LayoutMode::Radial,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };

        // Seed starter branches
        doc.apply_without_history(Command::AddChild {
            parent: root,
            text: "Project Scope".into(),
        });
        doc.apply_without_history(Command::AddChild {
            parent: root,
            text: "Milestones".into(),
        });
        doc.apply_without_history(Command::AddChild {
            parent: root,
            text: "Resources".into(),
        });
        doc.selected = Some(root);
        doc.recompute_layout();
        doc
    }

    /// A document holding only a central topic, used as the target of imports.
    pub fn empty(text: String) -> Self {
        let mut topics = SlotMap::with_key();
        let root = topics.insert_with_key(|id| Topic {
            id,
            parent: None,
            children: Vec::new(),
            text,
            notes: String::new(),
            priority: None,
            progress: None,
            collapsed: false,
            color: [30, 41, 59],
            pos: [0.0, 0.0],
            size: [150.0, 44.0],
        });

        Self {
            topics,
            root,
            selected: Some(root),
            layout_mode: LayoutMode::Radial,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Adds a child without recording undo history or recomputing the layout.
    pub fn append_child(&mut self, parent: TopicId, text: String) -> Option<TopicId> {
        self.apply_without_history(Command::AddChild { parent, text })
    }

    pub fn execute(&mut self, cmd: Command) -> Option<TopicId> {
        if let Ok(snapshot) = serde_json::to_string(self) {
            self.undo_stack.push(snapshot);
            self.redo_stack.clear();
        }
        let created = self.apply_without_history(cmd);
        self.recompute_layout();
        created
    }

    pub fn undo(&mut self) {
        if let Some(prev_json) = self.undo_stack.pop() {
            if let Ok(curr_json) = serde_json::to_string(self) {
                self.redo_stack.push(curr_json);
            }
            if let Ok(mut restored) = serde_json::from_str::<MindMapDoc>(&prev_json) {
                restored.undo_stack = std::mem::take(&mut self.undo_stack);
                restored.redo_stack = std::mem::take(&mut self.redo_stack);
                *self = restored;
                self.recompute_layout();
            }
        }
    }

    pub fn redo(&mut self) {
        if let Some(next_json) = self.redo_stack.pop() {
            if let Ok(curr_json) = serde_json::to_string(self) {
                self.undo_stack.push(curr_json);
            }
            if let Ok(mut restored) = serde_json::from_str::<MindMapDoc>(&next_json) {
                restored.undo_stack = std::mem::take(&mut self.undo_stack);
                restored.redo_stack = std::mem::take(&mut self.redo_stack);
                *self = restored;
                self.recompute_layout();
            }
        }
    }

    fn apply_without_history(&mut self, cmd: Command) -> Option<TopicId> {
        match cmd {
            Command::AddChild { parent, text } => {
                if !self.topics.contains_key(parent) {
                    return None;
                }
                let root_child_count = self.topics[self.root].children.len();
                let parent_color = self.topics[parent].color;
                let color = if parent == self.root {
                    BRANCH_PALETTE[root_child_count % BRANCH_PALETTE.len()]
                } else {
                    parent_color
                };

                let new_id = self.topics.insert_with_key(|id| Topic {
                    id,
                    parent: Some(parent),
                    children: Vec::new(),
                    text,
                    notes: String::new(),
                    priority: None,
                    progress: None,
                    collapsed: false,
                    color,
                    pos: [0.0, 0.0],
                    size: [120.0, 34.0],
                });

                if let Some(p) = self.topics.get_mut(parent) {
                    p.collapsed = false;
                    p.children.push(new_id);
                }
                self.selected = Some(new_id);
                Some(new_id)
            }
            Command::AddSibling { target, text } => {
                if target == self.root {
                    return self.apply_without_history(Command::AddChild {
                        parent: self.root,
                        text,
                    });
                }
                let parent = self.topics.get(target).and_then(|t| t.parent)?;
                let new_id = self.apply_without_history(Command::AddChild { parent, text })?;
                if let Some(p) = self.topics.get_mut(parent) {
                    p.children.pop();
                    if let Some(idx) = p.children.iter().position(|&c| c == target) {
                        p.children.insert(idx + 1, new_id);
                    } else {
                        p.children.push(new_id);
                    }
                }
                Some(new_id)
            }
            Command::RenameTopic { id, text } => {
                if let Some(t) = self.topics.get_mut(id) {
                    t.text = text;
                }
                None
            }
            Command::DeleteTopic { id } => {
                if id == self.root {
                    return None;
                }
                let parent = self.topics.get(id).and_then(|t| t.parent);
                if let Some(p_id) = parent {
                    if let Some(p) = self.topics.get_mut(p_id) {
                        p.children.retain(|&c| c != id);
                    }
                }
                self.remove_subtree(id);
                self.selected = parent.or(Some(self.root));
                None
            }
            Command::ToggleCollapse { id } => {
                if let Some(t) = self.topics.get_mut(id) {
                    if !t.children.is_empty() {
                        t.collapsed = !t.collapsed;
                    }
                }
                None
            }
            Command::SetPriority { id, priority } => {
                if let Some(t) = self.topics.get_mut(id) {
                    t.priority = priority;
                }
                None
            }
            Command::SetProgress { id, progress } => {
                if let Some(t) = self.topics.get_mut(id) {
                    t.progress = progress;
                }
                None
            }
            Command::SetNotes { id, notes } => {
                if let Some(t) = self.topics.get_mut(id) {
                    t.notes = notes;
                }
                None
            }
            Command::SetLayoutMode(mode) => {
                self.layout_mode = mode;
                None
            }
        }
    }

    fn remove_subtree(&mut self, id: TopicId) {
        if let Some(topic) = self.topics.remove(id) {
            for child in topic.children {
                self.remove_subtree(child);
            }
        }
    }

    /// Recomputes node sizes and non-overlapping tree coordinates.
    pub fn recompute_layout(&mut self) {
        // 1. Estimate node bounding boxes based on text and badges
        let ids: Vec<TopicId> = self.topics.keys().collect();
        for id in ids {
            let t = &mut self.topics[id];
            let is_root = id == self.root;
            let badge_extra = if t.priority.is_some() { 26.0 } else { 0.0 }
                + if t.progress.is_some() { 34.0 } else { 0.0 };
            let char_w = if is_root { 9.5 } else { 8.0 };
            let min_w = if is_root { 140.0 } else { 90.0 };
            let w = (t.text.chars().count() as f32 * char_w + 32.0 + badge_extra).max(min_w);
            let h = if is_root { 46.0 } else { 32.0 };
            t.size = [w, h];
        }

        // 2. Place root at origin
        self.topics[self.root].pos = [0.0, 0.0];
        let root_children = self.topics[self.root].children.clone();
        if root_children.is_empty() || self.topics[self.root].collapsed {
            return;
        }

        let h_gap = 60.0;
        let v_gap = 18.0;

        match self.layout_mode {
            LayoutMode::RightTree => {
                let total_h: f32 = root_children
                    .iter()
                    .map(|&c| self.subtree_height(c, v_gap))
                    .sum::<f32>()
                    + v_gap * (root_children.len().saturating_sub(1) as f32);

                let mut cursor_y = -total_h / 2.0;
                let root_half_w = self.topics[self.root].size[0] / 2.0;

                for child in root_children {
                    let sub_h = self.subtree_height(child, v_gap);
                    let child_half_w = self.topics[child].size[0] / 2.0;
                    let x = root_half_w + h_gap + child_half_w;
                    let y = cursor_y + sub_h / 2.0;
                    self.layout_subtree(child, x, y, 1.0, h_gap, v_gap);
                    cursor_y += sub_h + v_gap;
                }
            }
            LayoutMode::Radial => {
                // Split main branches cleanly between right (even indices) and left (odd indices)
                let mut right_branches = Vec::new();
                let mut left_branches = Vec::new();
                for (i, &child) in root_children.iter().enumerate() {
                    if i % 2 == 0 {
                        right_branches.push(child);
                    } else {
                        left_branches.push(child);
                    }
                }

                let root_half_w = self.topics[self.root].size[0] / 2.0;
                self.layout_side(&right_branches, root_half_w, 1.0, h_gap, v_gap);
                self.layout_side(&left_branches, root_half_w, -1.0, h_gap, v_gap);
            }
        }
    }

    fn layout_side(
        &mut self,
        branches: &[TopicId],
        root_half_w: f32,
        dir: f32,
        h_gap: f32,
        v_gap: f32,
    ) {
        if branches.is_empty() {
            return;
        }
        let total_h: f32 = branches
            .iter()
            .map(|&c| self.subtree_height(c, v_gap))
            .sum::<f32>()
            + v_gap * (branches.len().saturating_sub(1) as f32);

        let mut cursor_y = -total_h / 2.0;
        for &child in branches {
            let sub_h = self.subtree_height(child, v_gap);
            let child_half_w = self.topics[child].size[0] / 2.0;
            let x = dir * (root_half_w + h_gap + child_half_w);
            let y = cursor_y + sub_h / 2.0;
            self.layout_subtree(child, x, y, dir, h_gap, v_gap);
            cursor_y += sub_h + v_gap;
        }
    }

    fn subtree_height(&self, id: TopicId, v_gap: f32) -> f32 {
        let topic = &self.topics[id];
        if topic.collapsed || topic.children.is_empty() {
            return topic.size[1];
        }
        let children_h: f32 = topic
            .children
            .iter()
            .map(|&c| self.subtree_height(c, v_gap))
            .sum::<f32>()
            + v_gap * (topic.children.len().saturating_sub(1) as f32);
        topic.size[1].max(children_h)
    }

    fn layout_subtree(
        &mut self,
        id: TopicId,
        x: f32,
        y: f32,
        dir: f32,
        h_gap: f32,
        v_gap: f32,
    ) {
        self.topics[id].pos = [x, y];
        let collapsed = self.topics[id].collapsed;
        let children = self.topics[id].children.clone();
        if collapsed || children.is_empty() {
            return;
        }

        let total_h: f32 = children
            .iter()
            .map(|&c| self.subtree_height(c, v_gap))
            .sum::<f32>()
            + v_gap * (children.len().saturating_sub(1) as f32);

        let mut cursor_y = y - total_h / 2.0;
        let parent_half_w = self.topics[id].size[0] / 2.0;

        for child in children {
            let sub_h = self.subtree_height(child, v_gap);
            let child_half_w = self.topics[child].size[0] / 2.0;
            let child_x = x + dir * (parent_half_w + h_gap + child_half_w);
            let child_y = cursor_y + sub_h / 2.0;
            self.layout_subtree(child, child_x, child_y, dir, h_gap, v_gap);
            cursor_y += sub_h + v_gap;
        }
    }
}
