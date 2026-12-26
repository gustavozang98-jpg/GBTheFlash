//! Graphics defaults adapted from the GBTheFlash More Better PS5 Pro preset.
//! Explicit file and environment choices retain precedence.
use super::{Opt, Target, parse};

const SETTINGS: &[(&str, &str)] = &[
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "high"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
    ("ray_reconstruction", "on"),
    ("reflex", "boost"),
    ("texture_detail", "full"),
    ("rain_fix", "on"),
];

pub(super) fn apply(opts: &mut [Opt]) {
    let enabled = opts
        .iter()
        .find(|o| o.def.target == Target::FidelityProfile)
        .and_then(Opt::written)
        == Some(1.0);
    if !enabled {
        return;
    }
    for &(key, value) in SETTINGS {
        if let Some(opt) = opts.iter_mut().find(|o| o.def.key == key) {
            match parse(opt.def, value) {
                Some(pick) => opt.profile = pick,
                None => tracing::warn!(key, value, "PS5 Pro: unsupported setting value"),
            }
        } else {
            tracing::warn!(key, "PS5 Pro: setting is unavailable");
        }
    }
    // Raw reflections require Ray Reconstruction.
    let rr = opts
        .iter()
        .find(|o| o.def.target == Target::RayReconstruction)
        .and_then(Opt::written)
        == Some(1.0);
    if rr && let Some(opt) = opts.iter_mut().find(|o| o.def.target == Target::RawRr) {
        opt.profile = parse(opt.def, "on").flatten();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gbtheflash_game::settings::SETTINGS as DEFINITIONS;

    #[test]
    fn preset_values_exist_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for &(key, value) in SETTINGS {
            assert!(seen.insert(key), "duplicate {key}");
            let def = DEFINITIONS.iter().find(|d| d.key == key).expect(key);
            assert!(parse(def, value).is_some(), "{key}={value}");
        }
        assert!(
            DEFINITIONS
                .iter()
                .any(|d| d.target == Target::RawRr && parse(d, "on").is_some())
        );
    }

    fn option(key: &str, choice: Option<&str>) -> Opt {
        let def = DEFINITIONS.iter().find(|d| d.key == key).unwrap();
        let wanted = choice.and_then(|v| parse(def, v).unwrap());
        Opt {
            def,
            wanted,
            running: wanted,
            profile: None,
            queued: None,
            title: None,
            env: None,
        }
    }

    #[test]
    fn profile_respects_manual_choices_and_rr_dependency() {
        let mut opts = vec![
            option("ps5_pro_profile", Some("on")),
            option("lighting_quality", None),
            option("ray_reconstruction", Some("off")),
            option("rr_raw", None),
        ];
        apply(&mut opts);
        assert_eq!(opts[1].written(), Some(2.0));
        assert_eq!(opts[2].written(), Some(0.0));
        assert_eq!(opts[3].written(), None);
        opts[2].running = None;
        assert_eq!(opts[2].written(), Some(1.0));
        let mut off = vec![
            option("ps5_pro_profile", Some("off")),
            option("lighting_quality", None),
        ];
        apply(&mut off);
        assert_eq!(off[1].written(), None);
    }
}
