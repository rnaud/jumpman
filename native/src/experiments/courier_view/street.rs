//! Scene lighting and short vehicle horns. No sound files in the app bundle.
use super::*;
use bevy::audio::{AddAudioSource, Decodable, Source};
use std::num::NonZero;
use std::time::Duration;

pub fn setup(app: &mut App) {
    #[cfg(target_os = "ios")]
    app.add_systems(Update, speech.after(super::super::run_frame));
    app.add_audio_source::<Horn>()
        .add_systems(Update, (lighting, horn).after(super::super::run_frame));
}

fn lighting(
    bridge: Res<CourierBridge>,
    mut ambient: Option<ResMut<GlobalAmbientLight>>,
    mut lights: Query<(Entity, &mut DirectionalLight)>,
    mut original: Local<Option<(f32, Vec<(Entity, f32, Color)>)>>,
) {
    let Some(ambient) = ambient.as_mut() else {
        return;
    };
    let Some((dusk, night)) = bridge.daylight.filter(|_| bridge.on) else {
        if let Some((brightness, saved)) = original.take() {
            ambient.brightness = brightness;
            for (e, p, c) in saved {
                if let Ok((_, mut light)) = lights.get_mut(e) {
                    light.color = c;
                    light.illuminance = p;
                }
            }
        }
        return;
    };
    let (brightness, saved) = original.get_or_insert_with(|| (ambient.brightness, Vec::new()));
    ambient.brightness = *brightness * (1. - 0.24 * dusk - 0.54 * night);
    for (e, mut light) in &mut lights {
        let i = saved.iter().position(|t| t.0 == e).unwrap_or_else(|| {
            saved.push((e, light.illuminance, light.color));
            saved.len() - 1
        });
        let (_, power, color) = saved[i];
        light.illuminance = power * (1. - 0.18 * dusk - 0.57 * night);
        light.color = color
            .mix(&Color::srgb(1., 0.67, 0.4), dusk)
            .mix(&Color::srgb(0.47, 0.60, 1.), night);
    }
}

#[derive(Asset, TypePath)]
struct Horn;
struct Tone(u32);
const RATE: u32 = 24000;
impl Decodable for Horn {
    type Decoder = Tone;
    fn decoder(&self) -> Tone {
        Tone(0)
    }
}
impl Iterator for Tone {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.0 >= RATE / 4 {
            return None;
        }
        let t = self.0 as f32 / RATE as f32;
        self.0 += 1;
        let env = (t * 160.).min(1.).min((0.25 - t) * 16.);
        let pulse = |f: f32| {
            let a = t * std::f32::consts::TAU * f;
            a.sin() + 0.3 * (a * 2.).sin() + 0.16 * (a * 3.).sin()
        };
        Some((pulse(390.) + pulse(488.)) * env * 0.083)
    }
}
impl Source for Tone {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> NonZero<u16> {
        NonZero::new(1).unwrap()
    }
    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(250))
    }
}
fn horn(
    mut commands: Commands,
    mut bridge: ResMut<CourierBridge>,
    mut assets: ResMut<Assets<Horn>>,
    audio: Option<Res<crate::audio::GameAudio>>,
) {
    if !bridge.honk {
        return;
    }
    bridge.honk = false;
    if bridge.on
        && audio.is_some_and(|a| !a.is_muted())
        && std::env::var_os("JUMPMAN_NO_AUDIO").is_none()
    {
        commands.spawn((AudioPlayer(assets.add(Horn)), PlaybackSettings::DESPAWN));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horn_has_a_finite_quiet_release() {
        let buf: Vec<_> = Horn.decoder().collect();
        assert_eq!(buf.len(), 6000);
        assert!(buf.iter().any(|v| v.abs() > 0.1));
        assert!(buf.iter().all(|v| v.abs() < 0.25));
        assert!(buf.last().unwrap().abs() < 0.001);
    }
}

#[cfg(target_os = "ios")]
fn speech(
    mut bridge: ResMut<CourierBridge>,
    audio: Option<Res<crate::audio::GameAudio>>,
    state: Res<AppState>,
    mut speaking: Local<bool>,
) {
    use std::ffi::{c_char, CString};
    extern "C" {
        fn jm_courier_direction(text: *const c_char, pitch: f32);
    }
    if !bridge.on
        || bridge.screen != Screen::None
        || *state != AppState::Playing
        || !audio.is_some_and(|a| !a.is_muted())
        || std::env::var_os("JUMPMAN_NO_AUDIO").is_some()
    {
        if bridge.direction.is_some() {
            bridge.direction = None;
        }
        if *speaking {
            unsafe {
                jm_courier_direction(std::ptr::null(), 1.);
            }
            *speaking = false;
        }
    } else if bridge.direction.is_some() {
        if let Some((line, pitch)) = bridge.direction.take() {
            if let Ok(text) = CString::new(line) {
                // The Objective-C bridge copies UTF-8 before dispatching to the main queue.
                unsafe {
                    jm_courier_direction(text.as_ptr(), pitch);
                }
                *speaking = true;
            }
        }
    }
}
