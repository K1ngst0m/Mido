//! Shared runtime and port adapters for Dagda, Masakado and Demonica.
pub mod art;
pub mod cache;
pub mod camera;
pub mod i18n;
pub mod input;
pub mod metrics;
pub mod mods;
pub mod pacing;
pub mod presenter;
pub mod profile;
pub mod saves;
pub mod scene;
pub mod sprites;
pub mod support;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Accept only the in-process compiler's image. The memory check verifies
/// guest code correspondence, not the provenance of native instructions.
pub fn bind_image(
    image: zakuro_aot::AotImage,
    hooks: &[(u32, zakuro_aot::OverrideFn)],
    state: zakuro_aot::PluginState,
    memory: &mut zakuro_core::memory::Memory,
) -> Result<(zakuro_core::recompiled::Library, usize)> {
    let count = image.entries.len();
    if count == 0 || !image.entries.windows(2).all(|w| w[0].0 < w[1].0) {
        return Err("AOT compiler returned invalid entries".into());
    }
    let mut library = zakuro_core::recompiled::Library::direct(
        image
            .into_loaded_exec()?
            .with_overrides(hooks)
            .with_plugin_state(state),
    );
    let stale = library.check(memory);
    if stale != 0 {
        return Err(
            format!("Executable changed since compilation ({stale} stale functions)").into(),
        );
    }
    Ok((library, count))
}

/// If the requested binding is in use, exchange it with the old one.
/// A partial hand-edited profile cannot strand an action without a key.
pub fn assign<T: Eq>(slots: &mut [T], row: usize, to: T) {
    if let Some(other) = slots.iter().position(|v| *v == to) {
        slots.swap(row, other)
    } else {
        slots[row] = to;
    }
}
