// Tag filter above the mod list: one chip per mod.io tag that the current profile
// actually uses. Selected chips narrow the list to mods carrying any of them.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ModTag {
    Qol,
    Gameplay,
    Audio,
    Visual,
    Framework,
}

impl ModTag {
    const ALL: [ModTag; 5] = [
        ModTag::Qol,
        ModTag::Gameplay,
        ModTag::Audio,
        ModTag::Visual,
        ModTag::Framework,
    ];

    fn label(self) -> &'static str {
        match self {
            ModTag::Qol => "QOL",
            ModTag::Gameplay => "GAMEPLAY",
            ModTag::Audio => "AUDIO",
            ModTag::Visual => "VISUAL",
            ModTag::Framework => "FRAMEWORK",
        }
    }

    fn is_set(self, tags: &ModioTags) -> bool {
        match self {
            ModTag::Qol => tags.qol,
            ModTag::Gameplay => tags.gameplay,
            ModTag::Audio => tags.audio,
            ModTag::Visual => tags.visual,
            ModTag::Framework => tags.framework,
        }
    }
}

/// Preselected chips for automated window captures (MINT_EASY_DEMO_FILTER).
pub(super) fn parse_filter(names: &str) -> BTreeSet<ModTag> {
    names
        .split(',')
        .filter_map(|n| {
            ModTag::ALL
                .into_iter()
                .find(|t| t.label().eq_ignore_ascii_case(n.trim()))
        })
        .collect()
}

/// Whether a row survives the filter. Mods without mod.io tags, such as local
/// files, carry no tag and are hidden while a filter is on.
pub(super) fn matches(filter: &BTreeSet<ModTag>, info: Option<&ModInfo>) -> bool {
    if filter.is_empty() {
        return true;
    }
    let Some(tags) = info.and_then(|i| i.modio_tags.as_ref()) else {
        return false;
    };
    filter.iter().any(|t| t.is_set(tags))
}

impl App {
    /// Chips for the tags present in this profile, plus a way back to everything.
    pub(super) fn ui_filter_chips(&mut self, ui: &mut Ui) {
        let mut present = BTreeSet::new();
        let profile = self.state.mod_data.active_profile.clone();
        self.state.mod_data.for_each_mod(&profile, |mc| {
            if let Some(tags) = self
                .state
                .store
                .get_mod_info(&mc.spec)
                .and_then(|i| i.modio_tags)
            {
                for tag in ModTag::ALL {
                    if tag.is_set(&tags) {
                        present.insert(tag);
                    }
                }
            }
        });
        // a tag can stay selected after the profile changed, so keep its chip
        for tag in &self.tag_filter {
            present.insert(*tag);
        }
        if present.is_empty() {
            return;
        }

        ui.label(RichText::new("Filter:").color(theme::pal().text_dim));
        for tag in present {
            let selected = self.tag_filter.contains(&tag);
            if filter_chip(ui, tag.label(), selected)
                .on_hover_text(
                    "Show only mods with this tag. Mods cannot be dragged while a filter is on.",
                )
                .clicked()
            {
                if selected {
                    self.tag_filter.remove(&tag);
                } else {
                    self.tag_filter.insert(tag);
                }
            }
        }
        if !self.tag_filter.is_empty()
            && filter_chip(ui, "SHOW ALL", false)
                .on_hover_text("Clear the filter and show every mod again")
                .clicked()
        {
            self.tag_filter.clear();
        }
    }
}

fn filter_chip(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let (text, border, fill) = if selected {
        (theme::pal().accent_fg, theme::pal().accent_fg, theme::pal().accent_faint)
    } else {
        (theme::pal().text_dim, theme::pal().border_light, Color32::TRANSPARENT)
    };
    let res = egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(10.0).color(text));
        })
        .response;
    let res = res.interact(egui::Sense::click());
    if res.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    res
}
