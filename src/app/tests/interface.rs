//! Panels, menus, languages and themes.

use super::*;

#[test]
fn the_bar_switches_mode_language_and_theme() {
    let mut robot = Robot::with_board();
    let at = robot.control(Language::En.strings().switch_theme).unwrap();
    robot.click(at);
    let light = crate::ui::theme::ThemeChoice::Light;
    assert_eq!(robot.app.settings.theme, light);
    robot.frame(vec![]);
    assert_eq!(robot.app.palette, light.palette());
    let at = robot.control("Prototype").unwrap();
    robot.click(at);
    assert_eq!(robot.app.mode, Mode::Prototype);
    // All events of a click can also arrive at once.
    let at = robot.control("TR").unwrap();
    robot.frame(vec![
        Event::PointerMoved(at),
        Robot::button(at, true, Modifiers::NONE),
        Robot::button(at, false, Modifiers::NONE),
    ]);
    assert_eq!(robot.app.settings.language, Language::Tr);
    let at = robot.control("Dosya").unwrap();
    robot.click(at);
    assert!(eframe::egui::Popup::is_any_open(&robot.ctx));
}

/// Clicks count while the last ones are still being animated.
#[test]
fn animations_do_not_swallow_clicks() {
    let mut robot = Robot::with_board();
    robot.pace = 1.0 / 60.0;
    let start = robot.app.settings.theme;
    let switch = robot.control(Language::En.strings().switch_theme).unwrap();
    for round in 0..6 {
        let before = robot.app.settings.theme;
        robot.click(switch);
        assert_eq!(robot.app.settings.theme, before.toggled(), "round {round}");
        // Some rounds leave enough time for the tooltip to appear.
        for _ in 0..round * 20 {
            robot.frame(vec![]);
        }
    }
    assert_eq!(robot.app.settings.theme, start);

    let at = robot.control("File").unwrap();
    robot.click(at);
    assert!(eframe::egui::Popup::is_any_open(&robot.ctx));
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(!eframe::egui::Popup::is_any_open(&robot.ctx));
    let at = robot.control("Rectangle").unwrap();
    robot.click(at);
    assert_eq!(robot.app.canvas.tool(), Tool::Rectangle);
    let at = robot.control("Select").unwrap();
    robot.click(at);
    assert_eq!(robot.app.canvas.tool(), Tool::Select);
    let at = robot.control("Assets").unwrap();
    robot.click(at);
    assert!(robot.app.left_tab == LeftTab::Assets);
}

/// A change of the view takes a moment and then rests.
#[test]
fn showing_everything_moves_smoothly() {
    let mut robot = Robot::with_board();
    let resting = robot.app.canvas.view.zoom;
    robot.pace = 1.0 / 60.0;
    robot.app.canvas.zoom_to(resting * 2.0);
    let mut last = resting;
    for _ in 0..8 {
        robot.frame(vec![]);
        let zoom = robot.app.canvas.view.zoom;
        assert!(zoom >= last && zoom < resting * 2.0, "{zoom} after {last}");
        last = zoom;
    }
    robot.app.zoom_to_fit();
    for _ in 0..30 {
        robot.frame(vec![]);
    }
    assert_close(robot.app.canvas.view.zoom / resting, 1.0);

    robot.app.settings.reduce_motion = true;
    robot.app.canvas.zoom_to(1.0);
    robot.frame(vec![]);
    assert_eq!(robot.app.canvas.view.zoom, 1.0);
}

/// Missing characters would show up as empty boxes.
#[test]
fn the_font_has_every_character() {
    let robot = Robot::with_board();
    let texts = [
        include_str!("../../i18n/en.rs"),
        include_str!("../../i18n/tr.rs"),
        include_str!("../../i18n/names.rs"),
        include_str!("../../i18n/ai.rs"),
        include_str!("../../i18n/ai_errors.rs"),
        include_str!("../../ui/inspector/board.rs"),
        include_str!("../../ui/inspector/content.rs"),
        include_str!("../../ui/inspector/geometry.rs"),
        include_str!("../../ui/inspector/layout.rs"),
        include_str!("../../ui/inspector/links.rs"),
    ];
    let font = eframe::egui::FontId::proportional(13.0);
    for character in texts.concat().chars().filter(|c| !c.is_control()) {
        let has_glyph = robot
            .ctx
            .fonts_mut(|fonts| fonts.has_glyph(&font, character));
        assert!(has_glyph, "{character:?}");
    }
}

/// Every panel has to cope with every kind of content, in both languages,
/// themes and modes.
#[test]
fn every_selection_can_be_shown() {
    for (language, theme) in [
        (Language::En, crate::ui::theme::ThemeChoice::Dark),
        (Language::Tr, crate::ui::theme::ThemeChoice::Light),
    ] {
        let mut robot = Robot::new();
        robot.app.settings.language = language;
        robot.app.settings.theme = theme;
        robot.frame(vec![]);
        robot.app.start_dialog = None;
        for kit in Kit::ALL {
            robot.app.editor.add_boards(|document| kit.build(document));
        }
        robot.app.zoom_to_fit();
        let mut ids = Vec::new();
        for board in &robot.app.editor.document().artboards {
            for node in &board.nodes {
                node.walk(&mut |node| ids.push(node.id));
            }
        }
        for (index, id) in ids.into_iter().enumerate() {
            robot.app.editor.select(vec![id]);
            robot.app.mode = [Mode::Design, Mode::Prototype][index % 2];
            robot.app.left_tab =
                [LeftTab::Layers, LeftTab::Assets, LeftTab::Assistant][index / 2 % 3];
            robot.frame(vec![]);
            robot.frame(vec![]);
            let edges = [
                toolbar::width(true) + PANEL_WIDTH + 3.0 * GAP,
                SIZE.x - PANEL_WIDTH - 2.0 * GAP - 1.0,
            ];
            for x in edges {
                let is_canvas = robot.app.canvas.point_at(pos2(x + 0.5, 400.0));
                assert!(is_canvas.is_some(), "node {id} makes a panel wider");
            }
        }
        robot.app.mode = Mode::Design;
        let components: Vec<Id> = robot
            .app
            .editor
            .document()
            .components
            .iter()
            .map(|component| component.id)
            .collect();
        for id in components {
            robot.app.editor.open_component(Some(id));
            robot.frame(vec![]);
        }
        robot.press(Modifiers::NONE, Key::Escape);
        assert_eq!(robot.app.editor.component(), None);
        robot.press(Modifiers::COMMAND, Key::E);
        assert!(robot.app.export_dialog.is_some());
        robot.frame(vec![]);
        robot.press(Modifiers::NONE, Key::Escape);
        assert!(robot.app.export_dialog.is_none());
        robot.press(Modifiers::NONE, Key::F5);
        assert!(robot.app.preview.is_some());
        robot.frame(vec![]);
    }
}
