use campfire_codec::JsonDefault;

/// The members of a glTF document the importer writes that glTF 2.0 gives a value when absent,
/// each with that value, so a model file leaves them out: a node's transform, a material's
/// factors, mode, sides and texture coordinate sets, the specular extension's factors, an
/// animation sampler's interpolation and a texture sampler's wrap (09-zero-hour.md, A model file
/// writes no default and no long float). A `pbrMetallicRoughness` its defaults emptied goes
/// after them, as its own absence gives the same.
pub(crate) const GLTF_DEFAULTS: &[JsonDefault] = &[
    default(&["nodes", "*", "rotation"], "[0,0,0,1]"),
    default(&["nodes", "*", "translation"], "[0,0,0]"),
    default(&["nodes", "*", "scale"], "[1,1,1]"),
    default(&["materials", "*", "alphaMode"], "\"OPAQUE\""),
    default(&["materials", "*", "alphaCutoff"], "0.5"),
    default(&["materials", "*", "doubleSided"], "false"),
    default(&["materials", "*", "emissiveFactor"], "[0,0,0]"),
    default(&["materials", "*", "emissiveTexture", "texCoord"], "0"),
    default(&["materials", "*", "normalTexture", "texCoord"], "0"),
    default(&["materials", "*", "normalTexture", "scale"], "1"),
    default(&["materials", "*", "occlusionTexture", "texCoord"], "0"),
    default(&["materials", "*", "occlusionTexture", "strength"], "1"),
    default(
        &["materials", "*", "pbrMetallicRoughness", "baseColorFactor"],
        "[1,1,1,1]",
    ),
    default(
        &[
            "materials",
            "*",
            "pbrMetallicRoughness",
            "baseColorTexture",
            "texCoord",
        ],
        "0",
    ),
    default(
        &["materials", "*", "pbrMetallicRoughness", "metallicFactor"],
        "1",
    ),
    default(
        &["materials", "*", "pbrMetallicRoughness", "roughnessFactor"],
        "1",
    ),
    default(
        &[
            "materials",
            "*",
            "pbrMetallicRoughness",
            "metallicRoughnessTexture",
            "texCoord",
        ],
        "0",
    ),
    default(&["materials", "*", "pbrMetallicRoughness"], "{}"),
    default(
        &[
            "materials",
            "*",
            "extensions",
            "KHR_materials_specular",
            "specularFactor",
        ],
        "1",
    ),
    default(
        &[
            "materials",
            "*",
            "extensions",
            "KHR_materials_specular",
            "specularColorFactor",
        ],
        "[1,1,1]",
    ),
    default(
        &["animations", "*", "samplers", "*", "interpolation"],
        "\"LINEAR\"",
    ),
    default(&["samplers", "*", "wrapS"], "10497"),
    default(&["samplers", "*", "wrapT"], "10497"),
];

const fn default(path: &'static [&'static str], value: &'static str) -> JsonDefault {
    JsonDefault { path, value }
}
