// What the picture of a hit does with light brighter than paper where nothing maps its image afterwards: it goes toward
// white, and keeps its hue as far as it can. A video game's damage model, game state only.

fn tone(light: vec3<f32>) -> vec3<f32> {
    let most = max(light.r, max(light.g, light.b));
    if most <= 0.8 {
        return light;
    }
    let hue = mix(light / most, vec3(1.0), clamp((most - 1.2) * 0.28, 0.0, 0.92));
    return hue * (0.8 + 0.2 * (1.0 - exp((0.8 - most) * 1.6)));
}
