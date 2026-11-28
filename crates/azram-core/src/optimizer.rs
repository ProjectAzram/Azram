//! Conservative real-time performance control.
//!
//! The controller only raises or lowers optional switches when sustained
//! measurements disagree with the target frame budget. It never guesses
//! hardware capabilities and every adjustment is reversible.

use std::collections::VecDeque;

pub const TARGET_FRAME_MS: f64 = 33.333;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameSample {
    pub frame_ms: f64,
    pub gpu_ms: f64,
    pub cpu_ms: f64,
    pub gpu_idle_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Actions {
    pub shader_prefetch: bool,
    pub async_submit: bool,
    pub async_present: bool,
    pub reduce_texture_streaming: bool,
}

#[derive(Debug)]
pub struct Controller {
    history: VecDeque<FrameSample>,
    limit: usize,
    target_ms: f64,
    consecutive_pressure: u32,
    consecutive_recovery: u32,
    pub actions: Actions,
}

impl Controller {
    pub fn new(limit: usize) -> Self {
        let limit = limit.clamp(8, 240);
        Self {
            history: VecDeque::with_capacity(limit),
            limit,
            target_ms: TARGET_FRAME_MS,
            consecutive_pressure: 0,
            consecutive_recovery: 0,
            actions: Actions::default(),
        }
    }

    pub fn observe(&mut self, sample: FrameSample) -> Actions {
        if !sample.frame_ms.is_finite()
            || sample.frame_ms <= 0.0
            || !sample.gpu_ms.is_finite()
            || !sample.cpu_ms.is_finite()
            || !sample.gpu_idle_ms.is_finite()
        {
            return self.actions;
        }

        if self.history.len() == self.limit {
            self.history.pop_front();
        }
        self.history.push_back(sample);

        if self.history.len() < 8 {
            return self.actions;
        }

        let frame_avg = self.history.iter().map(|sample| sample.frame_ms).sum::<f64>()
            / self.history.len() as f64;
        let gpu_avg = self.history.iter().map(|sample| sample.gpu_ms).sum::<f64>()
            / self.history.len() as f64;
        let gpu_idle_avg = self.history.iter().map(|sample| sample.gpu_idle_ms).sum::<f64>()
            / self.history.len() as f64;

        let pressure = frame_avg > self.target_ms * 1.08 || gpu_idle_avg > gpu_avg * 0.25;
        let recovery = frame_avg < self.target_ms * 0.94 && gpu_idle_avg < gpu_avg * 0.12;

        if pressure {
            self.consecutive_pressure = self.consecutive_pressure.saturating_add(1);
            self.consecutive_recovery = 0;
        } else if recovery {
            self.consecutive_recovery = self.consecutive_recovery.saturating_add(1);
            self.consecutive_pressure = 0;
        } else {
            self.consecutive_pressure = 0;
            self.consecutive_recovery = 0;
        }

        if self.consecutive_pressure >= 12 {
            self.actions.shader_prefetch = true;
            self.actions.async_submit = true;
            self.actions.async_present = true;
            self.actions.reduce_texture_streaming = gpu_idle_avg > gpu_avg * 0.25;
        } else if self.consecutive_recovery >= 30 {
            self.actions.shader_prefetch = false;
            self.actions.async_submit = false;
            self.actions.async_present = false;
            self.actions.reduce_texture_streaming = false;
        }

        self.actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_samples_do_not_change_actions() {
        let mut controller = Controller::new(60);
        assert_eq!(
            controller.observe(FrameSample {
                frame_ms: f64::NAN,
                gpu_ms: 20.0,
                cpu_ms: 10.0,
                gpu_idle_ms: 5.0,
            }),
            Actions::default()
        );
    }

    #[test]
    fn sustained_pressure_enables_reversible_actions() {
        let mut controller = Controller::new(60);
        for _ in 0..12 {
            for _ in 0..8 {
                controller.observe(FrameSample {
                    frame_ms: 42.0,
                    gpu_ms: 30.0,
                    cpu_ms: 20.0,
                    gpu_idle_ms: 12.0,
                });
            }
        }
        assert!(controller.actions.shader_prefetch);
        assert!(controller.actions.async_submit);
        assert!(controller.actions.async_present);
    }

    #[test]
    fn sustained_recovery_restores_default_actions() {
        let mut controller = Controller::new(60);
        controller.actions = Actions {
            shader_prefetch: true,
            async_submit: true,
            async_present: true,
            reduce_texture_streaming: true,
        };
        for _ in 0..31 {
            for _ in 0..8 {
                controller.observe(FrameSample {
                    frame_ms: 25.0,
                    gpu_ms: 15.0,
                    cpu_ms: 8.0,
                    gpu_idle_ms: 1.0,
                });
            }
        }
        assert_eq!(controller.actions, Actions::default());
    }
}
