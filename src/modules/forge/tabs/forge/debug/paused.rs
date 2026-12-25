//! What a person asks of the paused game: a value, another call of the stack, whether a breakpoint's condition holds.

use super::dbg::Var;
use super::*;
use crate::lang::dot_ember;

impl Engine {
    /// Asks the paused game for the value of an expression, written in the language of the call that is shown.
    /// The answer comes as `evaluation_return`.
    pub(super) fn evaluate(&mut self, text: &str) -> Result<(), String> {
        let Some((paused, call)) = self.paused.as_ref().and_then(|p| Some((p, p.frames.get(p.frame_sel)?))) else { return Ok(()) };
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        let ember = self.xf.x.ember.game.as_ref().filter(|_| dot_ember::is_ember(Path::new(&call.0)));
        let expression = ember.map_or_else(|| Ok(text.to_string()), |game| game.expression(call, text))?;
        if let Some(d) = &self.dbg {
            d.send("evaluate", vec![Var::Str(expression), Var::Int(paused.frame_sel as i64)]);
        }
        Ok(())
    }

    /// Shows another call of the paused game: its line, and its variables once the game has sent them.
    pub(super) fn select_call(&mut self, call: usize) {
        let Some(paused) = &mut self.paused else { return };
        let Some((file, line, _)) = paused.frames.get(call).cloned() else { return };
        paused.frame_sel = call;
        self.show_stop(&file, line);
        self.ask_variables();
    }

    pub(super) fn ask_variables(&mut self) {
        let Some(paused) = &mut self.paused else { return };
        paused.want_vars = usize::MAX;
        if let Some(d) = &self.dbg {
            d.send("get_stack_frame_vars", vec![Var::Int(paused.frame_sel as i64)]);
        }
    }

    /// The game stopped at a breakpoint with a condition, and this is what the condition gave.
    /// One that can't be worked out stops the game and says why, instead of never stopping it.
    pub(super) fn condition_answered(&mut self, answer: Result<Var, String>) {
        let Some(paused) = &mut self.paused else { return };
        paused.cond = None;
        match answer {
            Ok(value) if !value.is_true() => {
                self.paused = None;
                if let Some(d) = &self.dbg {
                    d.send("continue", vec![]);
                }
                return;
            }
            Ok(_) => {}
            Err(wrong) => paused.error = format!("The condition of this breakpoint can't be worked out: {wrong}"),
        }
        let call = paused.frame_sel;
        self.select_call(call);
    }
}
