//! Settings shared by the Vulkan upper-screen compositors. Host-drawn
//! menus and the separately sampled lower screen are outside this pass.
use toml_edit::DocumentMut;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    pub style: u32,
    pub mask: u32,
    pub gain: u8,
    pub sharpness: u8,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            style: 0,
            mask: 0,
            gain: 10,
            sharpness: 0,
        }
    }
}

impl Effects {
    pub fn read(doc: &DocumentMut) -> Self {
        let flag =
            |k: &str, default| doc.get(k).and_then(|v| v.as_bool()).unwrap_or(default) as u32;
        let number = |k: &str, default| doc.get(k).and_then(|v| v.as_integer()).unwrap_or(default);
        let style = match doc.get("filter").and_then(|v| v.as_str()) {
            Some("lcd") => 1,
            Some("crt") => 2,
            _ => 0,
        };
        let mask = flag("filter_scene", true)
            | (flag("filter_actors", true) << 1)
            | (flag("filter_ui", false) << 2);
        let gain = number("filter_gain", if style == 0 { 10 } else { 11 }).clamp(10, 13) as u8;
        let sharpness = number("sharpness", 0).clamp(0, 100) as u8;
        if mask == 0 || (style == 0 && gain == 10 && sharpness == 0) {
            return Self::default();
        }
        Self {
            style,
            mask,
            gain,
            sharpness,
        }
    }

    pub fn install(self, system: &mut zakuro_core::System, profile: &str) {
        if self.mask == 0 {
            return;
        }
        let mut keys = mido::art::layer_profile(profile);
        if let Some(title) = &system.title {
            mido::art::font_layers(title, &mut keys);
        }
        log::info!(
            "Display style={} mask={} keys={}",
            self.style,
            self.mask,
            keys.len()
        );
        system.gpu.display_layers(keys);
    }
}
#[test]
fn effects_are_opt_in_and_match_dagda_settings() {
    let read = |s: &str| Effects::read(&s.parse().unwrap());
    assert_eq!(read(""), Effects::default());
    assert_eq!(
        read("filter='lcd'"),
        Effects {
            style: 1,
            mask: 3,
            gain: 11,
            sharpness: 0
        }
    );
    assert_eq!(
        read("filter='crt'\nfilter_actors=false\nfilter_ui=true\nfilter_gain=99\nsharpness=-1"),
        Effects {
            style: 2,
            mask: 5,
            gain: 13,
            sharpness: 0
        }
    );
    assert_eq!(
        read("filter='lcd'\nfilter_actors=false\nfilter_scene=false"),
        Effects::default()
    );
}

#[test]
fn launcher_presets_and_file_settings_agree() {
    let m: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/recomplauncher.json"
    )))
    .unwrap();
    let init = &m["config"][0]["new"];
    for key in [
        "filter",
        "filter_scene",
        "filter_actors",
        "filter_ui",
        "sharpness",
        "filter_gain",
    ] {
        let setting = m["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == key)
            .unwrap();
        assert!(init[key].is_string());
        assert_eq!(setting["defaults"][key], init[key]);
        if key == "filter" {
            for (n, row) in setting["choices"].as_array().unwrap().iter().enumerate() {
                let cfg = format!("filter = {}", row["set"][key].as_str().unwrap());
                assert_eq!(Effects::read(&cfg.parse().unwrap()).style, n as u32);
            }
        }
    }
}
