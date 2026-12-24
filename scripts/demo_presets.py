"""Comparison presets, in the same order as the advanced graphics menu settings."""

PRESETS = ("low", "medium", "high")

# Native TOML key: (original INI key, first enabled preset). ! means inverted.
FLAGS = {
    "sky_texture": ("!SkyFlat", "medium"),
    "lens_flares": ("SunFlares", "medium"),
    "coronas": ("Coronas", "medium"),
    "bump_mapping": ("UseBumpmap", "high"),
    "portals": ("!NoPortals", "medium"),
    "light_styles": ("!nolightstyles", "medium"),
    "tex_procedures": ("texprocedures", "medium"),
    "show_fog": ("!NoFog", "medium"),
    "detail_textures": ("DetailTextures", "high"),
    "dynamic_lights": ("DynamicLights", "medium"),
    "model_lighting": ("!nolightcalc", "medium"),
    "mip_mapping": ("usemipmapping", "low"),
    "compressed_textures": ("CompressTextures", None),
    "enhanced_shadows": ("Shadows", "high"),
    "anisotropic_filtering": ("Texture_Filter_Anisotropic", "high"),
    "particles": ("!NoParticles", "medium"),
    "trees": ("Trees", "high"),
    "hw_lights": ("HWLights", "high"),
    "mipmap_quality_high": ("!SimpleMipmaps", "medium"),
    "texture_quality_high": ("texresolution", "medium"),
    "fog_quality_high": ("!FogNoTess", "high"),
    "sky_quality_high": ("SkyQuality", "high"),
}


def settings(preset):
    level = PRESETS.index(preset)
    native, original = {}, {}
    for key, (ini, minimum) in FLAGS.items():
        enabled = minimum is not None and level >= PRESETS.index(minimum)
        native[key] = enabled
        original[ini.lstrip("!")] = int(enabled != ini.startswith("!"))
    native["world_detail"] = 2 - level
    original["CurveSubdivisions"] = (6, 4, 2)[level]
    native["trilinear_filter"] = preset == "high"
    original["texturefilter"] = "GL_LINEAR_MIPMAP_LINEAR" if native["trilinear_filter"] else "GL_LINEAR_MIPMAP_NEAREST"
    return native, original
