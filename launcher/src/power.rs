use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action { Original, Reboot, Shutdown, RestartLauncher }

impl Action {
    fn title(self) -> &'static str {
        match self {
            Self::Original => "Voltar ao menu original",
            Self::Reboot => "Reiniciar console",
            Self::Shutdown => "Desligar console",
            Self::RestartLauncher => "Reiniciar Felivium",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            Self::Original => "Retorna ao EmulationStation no portátil.",
            Self::Reboot => "Reinicia o sistema do portátil.",
            Self::Shutdown => "Encerra o sistema do portátil com segurança.",
            Self::RestartLauncher => "Reabre o launcher sem reiniciar o computador.",
        }
    }
}

const OPTIONS: [Action; 3] = [Action::Original, Action::Reboot, Action::Shutdown];

#[derive(Clone, Copy)]
enum View {
    List,
    Advanced,
    Confirm { action: Action, yes: bool },
    Simulation(Action),
    Requested(Action),
    Failed(Action),
}

pub(super) struct Power {
    cursor: usize,
    view: View,
    hardware: bool,
}

pub(super) enum Outcome { Stay, Close, RestartLauncher, ExitToOriginal }

impl Power {
    pub(super) fn new() -> Self {
        Self::for_port(false)
    }

    pub(super) fn for_port(opt_in: bool) -> Self {
        Self { cursor: 0, view: View::List,
            hardware: opt_in && cfg!(all(target_os = "linux", target_arch = "aarch64")) }
    }

    pub(super) fn preview_confirm() -> Self {
        Self { cursor: 2, view: View::Confirm { action: Action::Shutdown, yes: false }, hardware: false }
    }

    pub(super) fn input(&mut self, key: Keycode) -> Outcome {
        self.input_with(key, request_system_action)
    }

    fn input_with(&mut self, key: Keycode, request: impl FnOnce(Action) -> bool) -> Outcome {
        let accept = matches!(key, Keycode::Return | Keycode::KpEnter);
        match self.view {
            View::List => match key {
                Keycode::Escape | Keycode::M | Keycode::Tab => return Outcome::Close,
                Keycode::Up => self.cursor = self.cursor.saturating_sub(1),
                Keycode::Down => self.cursor = (self.cursor + 1).min(OPTIONS.len()),
                _ if accept => {
                    self.view = OPTIONS.get(self.cursor).map_or(View::Advanced, |&action|
                        View::Confirm { action, yes: false });
                }
                _ => {}
            },
            View::Advanced => {
                if key == Keycode::Escape { self.view = View::List; }
                else if accept {
                    self.view = View::Confirm { action: Action::RestartLauncher, yes: false };
                }
            }
            View::Confirm { action, yes } => {
                let previous = if action == Action::RestartLauncher { View::Advanced } else { View::List };
                match key {
                    Keycode::Left => self.view = View::Confirm { action, yes: false },
                    Keycode::Right => self.view = View::Confirm { action, yes: true },
                    Keycode::Escape => self.view = previous,
                    _ if accept && !yes => self.view = previous,
                    _ if accept && action == Action::RestartLauncher => return Outcome::RestartLauncher,
                    _ if accept && !self.hardware => self.view = View::Simulation(action),
                    _ if accept && action == Action::Original => return Outcome::ExitToOriginal,
                    _ if accept => {
                        self.view = if request(action) { View::Requested(action) } else { View::Failed(action) };
                    }
                    _ => {}
                }
            }
            View::Simulation(_) | View::Failed(_) if accept || key == Keycode::Escape => self.view = View::List,
            _ => {}
        }
        Outcome::Stay
    }

    pub(super) fn draw(&self, c: &mut Canvas<Window>, t: &mut Lettering) -> Result<(), String> {
        c.set_blend_mode(BlendMode::Blend);
        c.set_draw_color(Color::RGBA(7, 12, 19, 206));
        c.fill_rect(None)?;
        c.set_blend_mode(BlendMode::None);
        rounded(c, 188, 111, 648, 546, 16, theme::palette().panel)?;
        let (heading, subtitle) = match self.view {
            View::List => ("Energia", if self.hardware {"Modo portátil"} else {"Modo de simulação"}),
            View::Advanced => ("Avançado", "Ações do launcher"),
            View::Confirm { action, .. } => (action.title(), "Confirmação"),
            View::Simulation(action) => (action.title(), "Simulação concluída"),
            View::Requested(action) => (action.title(), "Solicitação aceita pelo sistema"),
            View::Failed(action) => (action.title(), "Ação não executada"),
        };
        say!(c,t,heading,38,true,228,161,0.0,WHITE);
        say!(c,t,subtitle,20,false,230,204,0.0,theme::palette().accent);
        match self.view {
            View::List => {
                for (i, action) in OPTIONS.into_iter().enumerate() {
                    let y = 232 + i as i32 * 86;
                    box_focus(c, 220, y, 584, 74, self.cursor==i, if self.cursor==i { theme::palette().selected } else { theme::palette().background })?;
                    say!(c,t,action.title(),25,true,243,y+22,0.0,WHITE);
                    say!(c,t,action.detail(),18,false,243,y+50,0.0,MUTED);
                }
                box_focus(c, 220, 510, 584, 51, self.cursor==3, if self.cursor==3 { theme::palette().selected } else { theme::palette().panel })?;
                say!(c,t,"Avançado",22,false,244,535,0.0,MUTED);
                say!(c,t,"›",26,false,780,535,1.0,theme::palette().accent);
            }
            View::Advanced => {
                box_focus(c, 220, 260, 584, 100, true, theme::palette().selected)?;
                say!(c,t,"Reiniciar Felivium",27,true,244,290,0.0,WHITE);
                say!(c,t,"Seus jogos e saves não serão alterados.",21,false,244,330,0.0,MUTED);
            }
            View::Confirm { action, yes } => {
                if action == Action::RestartLauncher {
                    say!(c,t,"Só o Felivium será reaberto.",24,false,232,278,0.0,WHITE);
                    say!(c,t,"As preferências salvas serão mantidas.",19,false,232,327,0.0,MUTED);
                } else {
                    say!(c,t,action.detail(),23,false,232,278,0.0,WHITE);
                    if !self.hardware {
                        say!(c,t,"Esta ação é apenas uma simulação.",20,false,232,327,0.0,MUTED);
                    }
                }
                for (i, label) in ["Cancelar", "Confirmar"].into_iter().enumerate() {
                    let x = 232 + i as i32 * 288;
                    let selected = (i == 1) == yes;
                    box_focus(c, x, 417, 272, 69, selected, if selected { theme::palette().selected } else { theme::palette().background })?;
                    say!(c,t,label,24,selected,x+136,452,0.5,WHITE);
                }
            }
            View::Simulation(_) => {
                say!(c,t,"Nenhuma ação de energia foi executada.",25,false,232,282,0.0,WHITE);
                say!(c,t,"As ações reais exigem o modo portátil.",20,false,232,332,0.0,MUTED);
            }
            View::Requested(_) => {
                say!(c,t,"Aguarde o console concluir a ação.",25,false,232,282,0.0,WHITE);
            }
            View::Failed(_) => {
                say!(c,t,"O sistema não aceitou o pedido.",25,false,232,282,0.0,WHITE);
                say!(c,t,"Volte ao menu original e tente por lá.",20,false,232,332,0.0,MUTED);
            }
        }
        let hints = if matches!(self.view, View::Confirm { .. }) { "← →  Escolher   ·   A  Selecionar   ·   B  Cancelar" }
            else if matches!(self.view, View::Requested(_)) { "Aguarde…" }
            else { "A  Selecionar   ·   B  Voltar" };
        say!(c,t,hints,19,false,796,620,1.0,MUTED);
        Ok(())
    }
}

fn request_system_action(action: Action) -> bool {
    // Runtime opt-in is also required at the call site. Never invoke this
    // command from a non-portable build, even when testing the menu.
    if !cfg!(all(target_os = "linux", target_arch = "aarch64")) { return false; }
    let verb = match action {
        Action::Reboot => "reboot",
        Action::Shutdown => "poweroff",
        _ => return false,
    };
    use std::process::{Command, Stdio};
    match Command::new("/usr/bin/systemctl")
        .args(["--no-ask-password", "--no-block", verb])
        .stdin(Stdio::null()).output()
    {
        Ok(output) if output.status.success() => true,
        Ok(output) => {
            eprintln!("Felivium: systemctl {verb}: {}", String::from_utf8_lossy(&output.stderr).trim());
            false
        }
        Err(error) => {
            eprintln!("Felivium: systemctl {verb}: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_gates_and_never_runs_real_requests() {
        for (cursor, action) in OPTIONS.into_iter().enumerate() {
            let mut power = Power { cursor, view: View::List, hardware: true };
            let noop = |_| panic!("Não deveria chamar o sistema sem confirmação");
            let _ = power.input_with(Keycode::Return, noop);
            let _ = power.input_with(Keycode::Return, noop); // Cancel is default.
            assert!(matches!(power.view, View::List));
            let _ = power.input_with(Keycode::Return, noop);
            let _ = power.input_with(Keycode::Right, noop);
            let result = power.input_with(Keycode::Return, |actual| {
                assert_ne!(action, Action::Original);
                assert_eq!(actual, action);
                false
            });
            if action == Action::Original {
                assert!(matches!(result, Outcome::ExitToOriginal));
                continue;
            }
            assert!(matches!(power.view, View::Failed(a) if a==action));
            let _ = power.input_with(Keycode::Escape, noop);
            let _ = power.input_with(Keycode::Return, noop);
            let _ = power.input_with(Keycode::Right, noop);
            let _ = power.input_with(Keycode::Return, |actual| { assert_eq!(actual, action); true });
            assert!(matches!(power.view, View::Requested(a) if a==action));
            let _ = power.input_with(Keycode::Return, noop); // cannot double-submit
        }
        if !cfg!(all(target_os = "linux", target_arch = "aarch64")) {
            assert!(!Power::for_port(true).hardware);
        }
        assert!(!Power::new().hardware);
    }
}

pub(super) fn test() {
    let mut ui = Ui::new();
    let press = |button| Event::ControllerButtonDown { timestamp: 0, which: 1, button };
    ui.handle(press(Button::Start));
    ui.handle(press(Button::Back));
    ui.handle(press(Button::DPadUp));
    ui.handle(press(Button::A));
    assert!(ui.power.is_some() && !ui.system.quick && !ui.menu_open);
    // Every hardware action defaults to Cancel and remains a simulation.
    for (i, action) in OPTIONS.into_iter().enumerate() {
        ui.handle(press(Button::A));
        assert!(matches!(ui.power.as_ref().unwrap().view, View::Confirm { action:a, yes:false } if a==action));
        ui.handle(press(Button::A));
        assert!(matches!(ui.power.as_ref().unwrap().view, View::List));
        ui.handle(press(Button::A));
        ui.handle(press(Button::DPadRight));
        ui.handle(press(Button::A));
        assert!(matches!(ui.power.as_ref().unwrap().view, View::Simulation(a) if a==action));
        assert_eq!(ui.power.as_ref().unwrap().cursor, i);
        assert!(!ui.take_restart());
        ui.handle(press(Button::B));
        ui.handle(press(Button::DPadDown));
    }
    ui.handle(press(Button::A));
    assert!(matches!(ui.power.as_ref().unwrap().view, View::Advanced));
    ui.handle(press(Button::A));
    ui.handle(press(Button::DPadRight));
    ui.handle(press(Button::B));
    assert!(!ui.take_restart());
    ui.handle(press(Button::A));
    ui.handle(press(Button::DPadRight));
    ui.handle(press(Button::A));
    assert!(ui.take_restart());
    assert!(!ui.take_restart());
    ui.handle(press(Button::B));
    ui.handle(press(Button::B));
    ui.handle(press(Button::B));
    assert!(ui.power.is_none() && ui.page==Page::Home);
}
