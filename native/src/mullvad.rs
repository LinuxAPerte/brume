//! The mode that sends the pages through the proxy of Mullvad: its state, and the panel that turns it on. `ui/mullvad.js` is
//! the same panel in the web interface. `bars/mullvad.rs` draws it.

use serde_json::{Value, json};

use crate::{interface::Interface, menu::MenuKey, state::State, texts::Texts};

/// What the user can do in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Switch,
    /// Turns the mode on although the proxy does not answer.
    Anyway,
    /// Asks the proxy again, before the mode is on.
    Probe,
    /// The same once the mode is on.
    Check,
}

/// Turning the mode on without the proxy would block every page: the user must know it first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probing {
    Checking,
    Failed,
}

/// The panel while it is open.
#[derive(Debug, Default)]
pub struct Panel {
    /// What Enter uses.
    pub current: Option<Step>,
    pub scroll: f64,
    /// The keyboard moved: its part must be in sight.
    pub is_followed: bool,
}

/// The end of the names of its texts.
pub fn status(state: &State) -> &'static str {
    if !state.settings.mullvad {
        return "off";
    }
    match state.proxy.as_str() {
        "connected" => "connected",
        "unreachable" => "unreachable",
        _ => "checking",
    }
}

pub fn is_on(state: &State, probing: Option<Probing>) -> bool {
    state.settings.mullvad || probing == Some(Probing::Checking)
}

/// Why the mode was not turned on.
pub fn failure(state: &State, probing: Option<Probing>, texts: Texts) -> Option<String> {
    let settings = &state.settings;
    (probing == Some(Probing::Failed) && !settings.mullvad).then(|| {
        let text = texts.get("mullvad.probe-failed");
        let text = text.replace("{host}", &settings.proxy_host);
        text.replace("{port}", &settings.proxy_port.to_string())
    })
}

/// What the panel offers, from top to bottom.
pub fn steps(state: &State, probing: Option<Probing>) -> Vec<Step> {
    let mut steps = vec![Step::Switch];
    if status(state) == "unreachable" {
        steps.push(Step::Check);
    } else if probing == Some(Probing::Failed) && !state.settings.mullvad {
        steps.extend([Step::Anyway, Step::Probe]);
    }
    steps
}

impl Interface {
    /// Opens the panel, or closes it.
    pub fn toggle_mullvad(&mut self) {
        if self.view.mullvad.is_some() {
            return self.leave_panel();
        }
        self.stop_typing();
        self.close_menu();
        self.close_panels();
        self.view.last_gesture = self.view.now;
        self.view.mullvad = Some(Panel::default());
    }

    /// What was asked can be over.
    pub(crate) fn follow_mullvad(&mut self) {
        let steps = steps(&self.state, self.view.probing);
        if let Some(panel) = &mut self.view.mullvad {
            panel.current = panel.current.filter(|current| steps.contains(current));
        }
    }

    /// What the user presses while the panel has the keyboard.
    pub(crate) fn mullvad_key(&mut self, key: MenuKey) {
        self.view.last_gesture = self.view.now;
        let steps = steps(&self.state, self.view.probing);
        let Some(panel) = &mut self.view.mullvad else {
            return;
        };
        let count = steps.len();
        let rank = panel
            .current
            .and_then(|current| steps.iter().position(|&step| step == current));
        let next = match key {
            MenuKey::Close => return self.leave_panel(),
            MenuKey::Enter => {
                if let Some(current) = panel.current {
                    self.use_mullvad(current);
                }
                return;
            }
            MenuKey::Letter(_) | MenuKey::Right | MenuKey::Left => return,
            MenuKey::First => 0,
            MenuKey::Last => count - 1,
            MenuKey::Down | MenuKey::Next => rank.map_or(0, |rank| (rank + 1) % count),
            MenuKey::Up | MenuKey::Previous => {
                rank.map_or(count - 1, |rank| (rank + count - 1) % count)
            }
        };
        panel.current = Some(steps[next]);
        panel.is_followed = true;
    }

    /// With the mouse, the keyboard or a screen reader.
    pub(crate) fn use_mullvad(&mut self, step: Step) {
        // The part can be on the screen a moment longer than what it is for.
        if !steps(&self.state, self.view.probing).contains(&step) {
            return;
        }
        let turn = |is_on: bool| json!({ "cmd": "set", "change": { "mullvad": is_on } });
        let is_on = is_on(&self.state, self.view.probing);
        let (probing, command) = match step {
            Step::Switch if is_on => (None, turn(false)),
            Step::Switch | Step::Probe => {
                (Some(Probing::Checking), json!({ "cmd": "probe-proxy" }))
            }
            Step::Anyway => (None, turn(true)),
            Step::Check => (self.view.probing, json!({ "cmd": "check-proxy" })),
        };
        self.view.probing = probing;
        self.send(command);
    }

    /// The proxy answered, or not. The user may have changed their mind meanwhile.
    pub(crate) fn follow_probe(&mut self, message: &Value) {
        if self.view.probing != Some(Probing::Checking) {
            return;
        }
        let is_there = message["reachable"] == true;
        self.view.probing = (!is_there).then_some(Probing::Failed);
        if is_there {
            self.send(json!({ "cmd": "set", "change": { "mullvad": true } }));
        }
    }
}
