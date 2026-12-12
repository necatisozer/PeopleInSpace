//! PeopleInSpace desktop app for macOS, Linux and Windows: the replacement of
//! `compose-desktop`, with the same layout, colours, texts and loading behaviour.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod transport;

use common::{Assignment, PeopleInSpaceRepository, PersonListObserver, PersonListUiState, Subscription, IN_MEMORY_DATABASE};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Vec2};
use std::sync::{Arc, Mutex};

const SPACE_BLUE: Color32 = Color32::from_rgb(0x1E, 0x88, 0xE5);
const SPACE_DARK_BLUE: Color32 = Color32::from_rgb(0x0D, 0x47, 0xA1);
const SPACE_LIGHT_BLUE: Color32 = Color32::from_rgb(0xBB, 0xDE, 0xFB);
const SPACE_GRAY: Color32 = Color32::from_rgb(0x60, 0x7D, 0x8B);
const SPACE_LIGHT_GRAY: Color32 = Color32::from_rgb(0xEC, 0xEF, 0xF1);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("People In Space")
            .with_inner_size([1000.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "People In Space",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            // Whole rows are clickable, as in compose-desktop; selectable labels would take the click.
            cc.egui_ctx.all_styles_mut(|style| style.interaction.selectable_labels = false);
            Ok(Box::new(PeopleInSpaceApp::new(cc.egui_ctx.clone())))
        }),
    )
}

/// Keeps the latest people list and wakes the UI when it changes.
struct PeopleSink {
    people: Mutex<Vec<Assignment>>,
    ctx: egui::Context,
}

impl PersonListObserver for PeopleSink {
    fn on_state(&self, state: PersonListUiState) {
        // compose-desktop collected `fetchPeopleAsFlow()`: the cached rows, whatever the sync
        // state; an empty list showed the spinner.
        if let PersonListUiState::Success { result, .. } = state {
            *self.people.lock().unwrap() = result;
            self.ctx.request_repaint();
        }
    }
}

struct PeopleInSpaceApp {
    sink: Arc<PeopleSink>,
    selected: Option<String>,
    _repository: Arc<PeopleInSpaceRepository>,
    _subscription: Arc<Subscription>,
}

impl PeopleInSpaceApp {
    fn new(ctx: egui::Context) -> Self {
        // The JVM build kept the list in memory, so does this one.
        let repository = PeopleInSpaceRepository::new(
            IN_MEMORY_DATABASE.into(),
            Arc::new(transport::ReqwestTransport::new()),
        )
        .expect("an in-memory database always opens");
        let sink = Arc::new(PeopleSink { people: Mutex::new(Vec::new()), ctx });
        let subscription = repository.observe_person_list(sink.clone());
        Self { sink, selected: None, _repository: repository, _subscription: subscription }
    }
}

impl eframe::App for PeopleInSpaceApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let people = self.sink.people.lock().unwrap().clone();
        draw(ui, &people, &mut self.selected);
    }
}

/// The whole window: header, people list and details. Separate from the app so tests can
/// drive it without a network.
fn draw(ui: &mut egui::Ui, people: &[Assignment], selected: &mut Option<String>) {
    let is_loading = people.is_empty();

    egui::Panel::top("header")
        .exact_size(60.0)
        .frame(egui::Frame::new().fill(SPACE_BLUE).inner_margin(Margin::symmetric(16, 0)))
        .show(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new("People In Space").size(22.0).strong().color(Color32::WHITE));
            });
        });

    egui::Panel::left("people")
        .exact_size(280.0)
        .resizable(false)
        .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(8))
        .show(ui, |ui| {
            if is_loading {
                ui.centered_and_justified(|ui| ui.add(egui::Spinner::new().size(40.0)));
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for person in people {
                        if person_row(ui, person, selected.as_deref() == Some(&person.name)) {
                            *selected = Some(person.name.clone());
                        }
                    }
                });
            }
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(16))
        .show(ui, |ui| {
            match selected.as_ref().and_then(|name| people.iter().find(|p| &p.name == name)) {
                Some(person) => person_details(ui, person),
                None => {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Select a person to view details").size(20.0).strong().color(SPACE_GRAY));
                    });
                }
            }
        });
}

/// One row of the list; returns true when clicked.
fn person_row(ui: &mut egui::Ui, person: &Assignment, selected: bool) -> bool {
    let response = egui::Frame::new()
        .fill(if selected { SPACE_LIGHT_BLUE } else { Color32::WHITE })
        .stroke(egui::Stroke::new(1.0, SPACE_LIGHT_GRAY))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(12)
        .outer_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let avatar_colour = if selected { SPACE_BLUE } else { SPACE_GRAY };
                avatar(ui, person.person_image_url.as_deref(), avatar_colour);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    let name = if selected {
                        RichText::new(&person.name).size(20.0).strong().color(SPACE_DARK_BLUE)
                    } else {
                        RichText::new(&person.name).size(16.0)
                    };
                    ui.label(name);
                    let detail_colour = if selected { SPACE_DARK_BLUE.gamma_multiply(0.7) } else { SPACE_GRAY };
                    ui.label(RichText::new(format!("Spacecraft: {}", person.craft)).size(14.0).color(detail_colour));
                    if !person.nationality.trim().is_empty() {
                        ui.label(RichText::new(format!("Nationality: {}", person.nationality)).size(14.0).color(detail_colour));
                    }
                });
            });
        })
        .response
        .interact(Sense::click());
    // The row is the button; name it so screen readers (and tests) can find it.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &person.name));
    response.clicked()
}

/// 40 dp circle with the 32 dp photo inside, as in compose-desktop.
fn avatar(ui: &mut egui::Ui, url: Option<&str>, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 20.0, colour);
    if let Some(url) = url.filter(|u| !u.is_empty()) {
        let image_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(32.0));
        egui::Image::new(url).corner_radius(CornerRadius::same(16)).paint_at(ui, image_rect);
    }
}

fn person_details(ui: &mut egui::Ui, person: &Assignment) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new(&person.name).size(28.0).strong().color(SPACE_DARK_BLUE));
            ui.add_space(4.0);
            chip(ui, &format!("Aboard {}", person.craft), 16.0);
            if !person.nationality.trim().is_empty() {
                chip(ui, &format!("Nationality: {}", person.nationality), 14.0);
            }
            ui.add_space(24.0);

            match person.person_image_url.as_deref().filter(|u| !u.is_empty()) {
                Some(url) => {
                    ui.add(
                        egui::Image::new(url)
                            .fit_to_exact_size(Vec2::splat(280.0))
                            .maintain_aspect_ratio(true)
                            .corner_radius(CornerRadius::same(8)),
                    );
                }
                None => {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(280.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(8), SPACE_LIGHT_GRAY);
                    let initial = person.name.chars().next().map(String::from).unwrap_or_default();
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        initial,
                        egui::FontId::proportional(80.0),
                        SPACE_BLUE,
                    );
                }
            }
            ui.add_space(32.0);

            let bio = person.person_bio.as_deref().unwrap_or("No biography available for this astronaut.");
            if !bio.is_empty() {
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(egui::Stroke::new(1.0, SPACE_LIGHT_GRAY))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                            ui.label(RichText::new("Biography").size(18.0).strong().color(SPACE_DARK_BLUE));
                            ui.add_space(8.0);
                            ui.label(RichText::new(bio).size(16.0));
                        });
                    });
            }
        });
    });
}

fn chip(ui: &mut egui::Ui, text: &str, size: f32) {
    egui::Frame::new()
        .fill(SPACE_LIGHT_BLUE)
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(16, 6))
        .outer_margin(Margin::symmetric(0, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(size).color(SPACE_DARK_BLUE));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::Role;
    use egui_kittest::{kittest::Queryable as _, Harness};

    struct State {
        people: Vec<Assignment>,
        selected: Option<String>,
    }

    fn person(name: &str, craft: &str, nationality: &str, bio: Option<&str>) -> Assignment {
        Assignment {
            craft: craft.into(),
            name: name.into(),
            person_image_url: None,
            person_bio: bio.map(String::from),
            nationality: nationality.into(),
        }
    }

    fn harness(people: Vec<Assignment>) -> Harness<'static, State> {
        Harness::builder()
            .with_size(egui::vec2(1000.0, 700.0))
            .build_ui_state(|ui, s: &mut State| draw(ui, &s.people, &mut s.selected), State { people, selected: None })
    }

    #[test]
    fn clicking_a_person_shows_their_details() {
        let mut harness = harness(vec![
            person("Ada Lovelace", "ISS", "British", Some("First programmer.")),
            person("Bo", "Tiangong", "", None),
        ]);
        assert!(harness.query_by_label("Select a person to view details").is_some());
        assert!(harness.query_by_label("Spacecraft: Tiangong").is_some());

        harness.get_by_role_and_label(Role::Button, "Ada Lovelace").click();
        harness.run();

        assert_eq!(harness.state().selected.as_deref(), Some("Ada Lovelace"));
        assert!(harness.query_by_label("Aboard ISS").is_some());
        assert!(harness.query_by_label("Biography").is_some());
        assert!(harness.query_by_label("First programmer.").is_some());
        assert!(harness.query_by_label("Select a person to view details").is_none());
    }

    #[test]
    fn a_person_without_bio_or_nationality_gets_the_same_fallbacks_as_compose_desktop() {
        let mut harness = harness(vec![person("Bo", "Tiangong", "", None)]);
        harness.get_by_role_and_label(Role::Button, "Bo").click();
        harness.run();
        assert!(harness.query_by_label("No biography available for this astronaut.").is_some());
        assert!(harness.query_by_label_contains("Nationality").is_none());
    }

    #[test]
    fn an_empty_list_shows_the_loading_state() {
        let harness = harness(vec![]);
        assert!(harness.query_by_role_and_label(Role::Button, "Bo").is_none());
        assert!(harness.query_by_label("Select a person to view details").is_some());
    }
}
