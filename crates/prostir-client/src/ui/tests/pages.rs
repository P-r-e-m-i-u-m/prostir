//! The menu's pages: what they offer, name and highlight.

use super::*;

/// The menu names monitors as the PC's desktop does (`Prostir-4` is 4), never by
/// their ids (101, 102, 103 here): on every page, picked or not, in cinema mode.
#[test]
fn labels_never_show_ids() {
    assert_eq!(display_label("Prostir-4"), "4");
    assert_eq!(display_label("eDP-1"), "eDP-1");
    assert_eq!(display_label("Prostir-"), "Prostir-");
    let texts = |s: &UiState| -> Vec<String> {
        Panel::new()
            .build(s)
            .into_iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } => Some(text),
                Item::Button { label, .. } | Item::Wedge { label, .. } => Some(label),
                _ => None,
            })
            .collect()
    };
    let mut seen_labels = false;
    for tab in [Tab::Quick, Tab::Monitors, Tab::Settings(Section::Look)] {
        for selected in [None, Some(k(101)), Some(k(103))] {
            for cinema in [false, true] {
                let mut s = sample_state();
                s.tab = tab;
                s.selected = selected;
                s.settings.cinema = cinema;
                // The fourth one, off the map, shows as a small button.
                s.monitors.push(MonitorEntry {
                    id: k(107),
                    label: "6".into(),
                    seen: None,
                    scale: 100,
                    ..s.monitors[0].clone()
                });
                for t in texts(&s) {
                    for id in ["101", "102", "103", "107", "110"] {
                        assert!(!t.contains(id), "{t:?} shows id {id}");
                    }
                    seen_labels |= t == "Монітор 4" || t == "6";
                }
            }
        }
    }
    assert!(seen_labels, "the labels are shown");
}

/// The placeholder of a monitor being added is drawn at the monitor's own shape,
/// wide or tall.
#[test]
fn a_placeholder_takes_the_shape_of_its_monitor() {
    let mut p = Panel::new();
    for (w, h) in [(1024, 288), (1024, 576), (576, 1024)] {
        let image = p.placeholder_image("Adding a monitor…", w, h);
        assert_eq!(image.len(), (w * h * 4) as usize);
        // The middle is drawn (the text), the corner is not.
        assert!(image.iter().any(|b| *b != 0));
        assert_eq!(&image[..4], &[0, 0, 0, 0], "a rounded corner");
    }
}

#[test]
fn hover_and_click() {
    let mut p = Panel::new();
    p.set_state(&sample_state());
    assert!(p.render_if_dirty().is_some());
    assert!(p.render_if_dirty().is_none());
    // Close button in the top-right corner.
    p.hover(Some((WIDTH as f32 - 60.0, 56.0)));
    assert_eq!(p.hovered_action(), Some(Action::Close));
    assert!(p.render_if_dirty().is_some());
    p.hover(None);
    assert_eq!(p.hovered_action(), None);
}

/// The sizes to add are the PC's, and none can be added beyond its limit.
#[test]
fn sizes_come_from_the_pc() {
    let adds = |s: &UiState| -> Vec<(String, bool)> {
        Panel::new()
            .build(s)
            .into_iter()
            .filter_map(|i| match i {
                Item::Button {
                    label,
                    action: a @ (Some(Action::Add { .. }) | None),
                    ..
                } if label.contains('×') && !label.contains(' ') => Some((label, a.is_some())),
                _ => None,
            })
            .collect()
    };
    let mut s = sample_state();
    s.tab = Tab::Monitors;
    let offered = adds(&s);
    assert!(offered.contains(&("5120×1440".into(), true)), "{offered:?}");
    assert_eq!(offered.len(), 6);
    s.streams = usize::from(s.streams_max);
    assert!(
        adds(&s).iter().all(|(_, on)| !on),
        "at the headset's limit, of every PC together"
    );
    s.streams = 0;
    assert!(adds(&s).iter().any(|(_, on)| *on));
    s.limits.as_mut().unwrap().virtual_max = s.monitors.len() as u8;
    assert!(adds(&s).iter().all(|(_, on)| !on), "at the PC's limit");
    s.limits = None;
    assert!(adds(&s).iter().all(|(_, on)| !on), "before the PC said");
}

/// Every layout can be pressed, the chosen one too: pressed again, it lays the
/// monitors out anew.
#[test]
fn the_chosen_layout_can_be_pressed_again() {
    for preset in [Preset::Arc, Preset::Wall, Preset::Overhead] {
        let mut st = sample_state();
        st.tab = Tab::Monitors;
        st.settings.preset = preset;
        let presets: Vec<(Action, Style)> = Panel::new()
            .build(&st)
            .into_iter()
            .filter_map(|i| match i {
                Item::Button {
                    action: Some(a @ Action::Preset(_)),
                    style,
                    ..
                } => Some((a, style)),
                _ => None,
            })
            .collect();
        assert_eq!(presets.len(), 3, "{preset:?}");
        assert!(presets.contains(&(Action::Preset(preset), Style::Selected)));
    }
}

/// Drag has four choices in this order, one monitor, a row, all together and locked
/// (the PC's lock and the menu's "Locked" are the same), the one in use selected and
/// the other three pressable; locked, the way kept under it is not selected.
#[test]
fn drag_has_its_four_choices() {
    let ways = [
        Action::Drag(Drag::One),
        Action::Drag(Drag::Row),
        Action::Drag(Drag::All),
        Action::Lock(true),
    ];
    for (drag, locked, selected) in [
        (Drag::One, false, 0),
        (Drag::Row, false, 1),
        (Drag::All, false, 2),
        (Drag::One, true, 3),
        (Drag::All, true, 3),
    ] {
        let mut st = sample_state();
        st.tab = Tab::Monitors;
        st.settings.drag = drag;
        st.settings.locked = locked;
        let buttons: Vec<(Action, Style, Option<Action>)> = Panel::new()
            .build(&st)
            .into_iter()
            .filter_map(|i| match i {
                Item::Button {
                    key: Some(k),
                    style,
                    action,
                    ..
                } if ways.contains(&k) => Some((k, style, action)),
                _ => None,
            })
            .collect();
        assert_eq!(
            buttons.iter().map(|b| b.0).collect::<Vec<_>>(),
            ways,
            "in this order"
        );
        for (i, (key, style, action)) in buttons.iter().enumerate() {
            let on = i == selected;
            assert_eq!(*style == Style::Selected, on, "{drag:?} {locked}: {key:?}");
            assert_eq!(
                action.is_some(),
                !on,
                "{drag:?} {locked}: {key:?} pressable"
            );
        }
    }
}

/// The buttons of the page for which `is` holds of the control they stand for: label,
/// style, action.
fn control_buttons(st: &UiState, is: fn(Action) -> bool) -> Vec<(String, Style, Option<Action>)> {
    Panel::new()
        .build(st)
        .into_iter()
        .filter_map(|i| match i {
            Item::Button {
                label,
                style,
                action,
                key: Some(key),
                ..
            } if is(key) => Some((label, style, action)),
            _ => None,
        })
        .collect()
}

/// The curve: Flat, Gentle and Strong while no monitor has a bend of its own, the one
/// chosen selected and pressable again (it acts as choosing it does, as the layouts
/// do) and the others pressable; once a monitor has one, none of the three is the
/// choice, all can be pressed, and "Custom" stands fourth, selected, with nothing to
/// press. Where the runtime shows no curved layers the monitors are flat whatever
/// bends are kept: the choice stands, with no "Custom".
#[test]
fn the_curve_has_custom_once_a_monitor_has_a_bend() {
    let curves = [Curve::Flat, Curve::Gentle, Curve::Strong];
    let is_curve = |a| matches!(a, Action::Curve(_));
    for code in ["uk", "en"] {
        let texts = crate::lang::builtin(code);
        let words = [
            texts.t("headset-curve-flat"),
            texts.t("headset-curve-gentle"),
            texts.t("headset-curve-strong"),
        ];
        for curve in curves {
            let mut st = sample_state();
            st.texts = texts.clone();
            st.tab = Tab::Monitors;
            st.settings.curve = curve;
            // No monitor has a bend of its own: the three, the chosen one of them
            // selected and pressable.
            let buttons = control_buttons(&st, is_curve);
            assert_eq!(buttons.len(), 3, "{code} {curve:?}");
            for ((label, style, action), (&word, choice)) in
                buttons.iter().zip(words.iter().zip(curves))
            {
                assert_eq!(label, word);
                let chosen = choice == curve;
                assert_eq!(
                    *style == Style::Selected,
                    chosen,
                    "{code} {curve:?}: {label}"
                );
                assert_eq!(*action, Some(Action::Curve(choice)), "{code} {curve:?}");
            }
            // A monitor with a bend of its own: "Custom" instead of the choice.
            st.curve_own = true;
            let buttons = control_buttons(&st, is_curve);
            assert_eq!(buttons.len(), 4, "{code} {curve:?}");
            for ((label, style, action), (&word, choice)) in
                buttons.iter().zip(words.iter().zip(curves))
            {
                assert_eq!(label, word);
                assert_eq!(*style, Style::Normal, "{code} {curve:?}: {label}");
                assert_eq!(*action, Some(Action::Curve(choice)), "{code} {curve:?}");
            }
            let (label, style, action) = &buttons[3];
            assert_eq!(label, texts.t("headset-curve-custom"));
            assert_eq!((*style, *action), (Style::Selected, None), "{code}");
            // No curved layers: the monitors are flat, so there is no "Custom".
            st.curve_available = false;
            let buttons = control_buttons(&st, is_curve);
            assert_eq!(buttons.len(), 3, "{code} {curve:?}");
            assert_eq!(
                buttons.iter().filter(|b| b.1 == Style::Selected).count(),
                usize::from(curve == Curve::Flat),
                "{code} {curve:?}"
            );
        }
    }
}

/// The mouse hand has three choices in this order, left, right and both, the one set
/// selected and the other two pressable; there whether or not hands are tracked
/// (controllers have a mouse hand too), and apart from the palm menu's side.
#[test]
fn the_mouse_hand_has_its_three_choices() {
    let hands = [MouseHand::Left, MouseHand::Right, MouseHand::Both];
    let is_hand = |a| matches!(a, Action::MouseHand(_));
    assert_eq!(Settings::default().mouse_hand, MouseHand::Both);
    for code in ["uk", "en"] {
        let texts = crate::lang::builtin(code);
        for hands_available in [true, false] {
            for left_handed in [false, true] {
                for chosen in hands {
                    let mut st = sample_state();
                    st.texts = texts.clone();
                    st.tab = Tab::Settings(Section::Controls);
                    st.hands_available = hands_available;
                    st.settings.left_handed = left_handed;
                    st.settings.mouse_hand = chosen;
                    let buttons = control_buttons(&st, is_hand);
                    assert_eq!(buttons.len(), 3, "{code}");
                    for (i, (label, style, action)) in buttons.iter().enumerate() {
                        let on = hands[i] == chosen;
                        let word = [
                            texts.t("headset-mouse-hand-left"),
                            texts.t("headset-mouse-hand-right"),
                            texts.t("headset-mouse-hand-both"),
                        ][i];
                        assert_eq!(label, word);
                        assert_eq!(*style == Style::Selected, on, "{code} {chosen:?}");
                        assert_eq!(
                            *action,
                            (!on).then_some(Action::MouseHand(hands[i])),
                            "{code} {chosen:?}"
                        );
                    }
                }
            }
        }
    }
}

/// The buttons of a page standing for a profile: label, style, action.
fn profile_buttons(st: &UiState) -> Vec<(String, Style, Option<Action>)> {
    Panel::new()
        .build(st)
        .into_iter()
        .filter_map(|i| match i {
            Item::Button {
                label,
                style,
                action,
                key:
                    Some(
                        Action::ApplyProfile(_)
                        | Action::SaveProfile(_)
                        | Action::DeleteProfile(_)
                        | Action::NewProfile,
                    ),
                ..
            } => Some((label, style, action)),
            _ => None,
        })
        .collect()
}

/// The profile saved to or switched to last is the one highlighted, where it is
/// switched to (Quick and Profiles); saving over one or deleting one asks first;
/// a new one is saved from the setup as it is.
#[test]
fn the_active_profile_is_highlighted() {
    let mut st = sample_state();
    st.texts = crate::lang::builtin("en");
    st.profiles = vec!["Profile 1".into(), "Work".into()];
    st.active_profile = Some(1);

    st.tab = Tab::Quick;
    let quick = profile_buttons(&st);
    assert_eq!(
        quick,
        [
            (
                "Profile 1".into(),
                Style::Normal,
                Some(Action::ApplyProfile(0))
            ),
            (
                "Work".into(),
                Style::Selected,
                Some(Action::ApplyProfile(1))
            ),
        ]
    );

    st.tab = Tab::Profiles;
    let all = profile_buttons(&st);
    let save = |i| {
        (
            "Save here".to_owned(),
            Style::Normal,
            Some(Action::SaveProfile(i)),
        )
    };
    let delete = |i| {
        (
            "×".to_owned(),
            Style::Danger,
            Some(Action::DeleteProfile(i)),
        )
    };
    assert_eq!(
        all,
        [
            (
                "New profile".into(),
                Style::Normal,
                Some(Action::NewProfile)
            ),
            (
                "Profile 1".into(),
                Style::Normal,
                Some(Action::ApplyProfile(0))
            ),
            save(0),
            delete(0),
            (
                "Work".into(),
                Style::Selected,
                Some(Action::ApplyProfile(1))
            ),
            save(1),
            delete(1),
        ]
    );

    // Pressed once to save over it, or to delete it: it asks.
    st.confirm_save = Some(1);
    assert!(profile_buttons(&st).contains(&(
        "Replace?".into(),
        Style::Armed,
        Some(Action::SaveProfile(1))
    )));
    st.confirm_save = None;
    st.confirm_delete = Some(0);
    assert!(profile_buttons(&st).contains(&(
        "Press again to delete".into(),
        Style::Armed,
        Some(Action::DeleteProfile(0))
    )));
    st.confirm_delete = None;

    // Without monitors nothing is saved; at most twenty.
    let mut none = st.clone();
    none.monitors.clear();
    assert!(
        profile_buttons(&none)
            .iter()
            .filter(|(_, _, a)| matches!(a, Some(Action::NewProfile | Action::SaveProfile(_))))
            .count()
            == 0
    );
    let mut full = st.clone();
    full.profiles = (1..=crate::profiles::MAX_PROFILES)
        .map(|n| format!("Profile {n}"))
        .collect();
    assert_eq!(
        profile_buttons(&full)[0],
        ("New profile".into(), Style::Disabled, None)
    );
    // Ten a page: the second page has the rest, the page buttons say which.
    full.profile_page = 1;
    let second = profile_buttons(&full);
    assert!(second.iter().any(|(l, ..)| l == "Profile 11"));
    assert!(!second.iter().any(|(l, ..)| l == "Profile 10"));

    // None in use (the setup changed by hand, see `app`): none is marked.
    st.tab = Tab::Quick;
    st.active_profile = None;
    assert!(
        profile_buttons(&st)
            .iter()
            .all(|(_, style, _)| *style == Style::Normal)
    );
}

/// The error line shows on every page: the tabs, and also the pages before them
/// (no PC yet, pairing, a PC to pair with, another version, the first tips), so
/// what the store or the PC says while connecting is seen.
#[test]
fn the_error_line_is_on_every_page() {
    let says = |s: &UiState, what: &str| {
        Panel::new()
            .build(s)
            .iter()
            .any(|i| matches!(i, Item::Text { text, .. } if text == what))
    };
    let mut tabs = sample_state();
    tabs.error = Some("Not confirmed".into());
    let mut welcome = tabs.clone();
    welcome.host = None;
    let mut intro = tabs.clone();
    intro.intro = true;
    let mut pairing = welcome.clone();
    pairing.pairing = Some(PairingView {
        host: "PC".into(),
        code: None,
        typed: String::new(),
        failed: false,
        busy: false,
    });
    let mut offer = welcome.clone();
    offer.pair_offer = Some(("PC".into(), OfferWhy::New));
    let mut update = welcome.clone();
    update.update = Some((true, "0.12.3".into()));
    for (page, st) in [
        ("tabs", tabs),
        ("welcome", welcome),
        ("intro", intro),
        ("pairing", pairing),
        ("offer", offer),
        ("update", update),
    ] {
        assert!(says(&st, "Not confirmed"), "not on the {page} page");
    }
}

/// A PC of another version: the page says which side to update, and the person can
/// still pick another PC (one of those found, or another by its address) or leave this
/// one, though no session is open.
#[test]
fn another_version_still_offers_another_pc() {
    let mut st = sample_state();
    st.host = None;
    st.update = Some((true, "0.12.3".into()));
    st.found = vec![
        ("old-pc".into(), "192.168.1.10".into()),
        ("workstation".into(), "192.168.1.11".into()),
    ];
    let actions: Vec<Action> = Panel::new()
        .build(&st)
        .into_iter()
        .filter_map(|i| match i {
            Item::Button {
                action: Some(a), ..
            } => Some(a),
            _ => None,
        })
        .collect();
    assert!(actions.contains(&Action::ChangeHost), "{actions:?}");
    assert!(actions.contains(&Action::ConnectTo(1)), "{actions:?}");
    assert!(actions.contains(&Action::ShowKeypad), "{actions:?}");
    // Under the page's texts there is room for three.
    st.found = (0..5)
        .map(|i| (format!("pc-{i}"), format!("192.168.1.{i}")))
        .collect();
    let listed = Panel::new()
        .build(&st)
        .into_iter()
        .filter(|i| {
            matches!(
                i,
                Item::Button {
                    action: Some(Action::ConnectTo(_)),
                    ..
                }
            )
        })
        .count();
    assert_eq!(listed, 3);
}
