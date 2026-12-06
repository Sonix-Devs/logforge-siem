use crate::theme::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Solid,
    Glass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookPreference {
    Automatic,
    Solid,
    Glass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Backdrop,
    Panel,
    Card,
    Floating,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderingBudget {
    pub frame_budget_ms: f32,
    pub blur_cost_ratio: f32,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
}

impl RenderingBudget {
    pub const DEFAULT: Self = Self {
        frame_budget_ms: 8.0,
        blur_cost_ratio: 1.0,
        reduce_transparency: false,
        high_contrast: false,
    };
}

impl Default for RenderingBudget {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassRecipe {
    pub tint: Rgba,
    pub tint_alpha: u8,
    pub blur_radius: f32,
    pub blur_downsample: u32,
    pub edge_highlight: u8,
    pub inner_shadow: u8,
    pub specular_alpha: u8,
    pub shadow_offset_y: f32,
    pub shadow_blur: f32,
}

impl GlassRecipe {
    pub fn for_layer(layer: Layer) -> Self {
        Self::for_layer_on(layer, true)
    }

    pub fn for_layer_on(layer: Layer, dark: bool) -> Self {
        let base = Self {
            tint: if dark {
                Rgba::new(0x1E, 0x1E, 0x1E, 255)
            } else {
                Rgba::new(0xF3, 0xF3, 0xF3, 255)
            },
            tint_alpha: 96,
            blur_radius: 16.0,
            blur_downsample: 4,
            edge_highlight: 38,
            inner_shadow: 30,
            specular_alpha: 26,
            shadow_offset_y: 8.0,
            shadow_blur: 20.0,
        };
        match layer {
            Layer::Backdrop => base,
            Layer::Panel => Self {
                tint_alpha: 104,
                blur_radius: 20.0,
                shadow_offset_y: 10.0,
                shadow_blur: 24.0,
                ..base
            },
            Layer::Card => Self {
                tint_alpha: 112,
                blur_radius: 24.0,
                edge_highlight: 44,
                shadow_offset_y: 12.0,
                shadow_blur: 28.0,
                ..base
            },
            Layer::Floating => Self {
                tint_alpha: 128,
                blur_radius: 32.0,
                blur_downsample: 5,
                edge_highlight: 52,
                inner_shadow: 36,
                specular_alpha: 34,
                shadow_offset_y: 16.0,
                shadow_blur: 36.0,
                ..base
            },
        }
    }

    pub fn frame_cost_ms(&self, pixel_area: f32, budget: RenderingBudget) -> f32 {
        let blur_pixels = pixel_area / (self.blur_downsample * self.blur_downsample) as f32;
        let passes = 2.0;
        let per_megapixel = 2.5;
        (blur_pixels * passes * per_megapixel / 1_000_000.0) * budget.blur_cost_ratio
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub look: Look,
    pub glass: Option<GlassRecipe>,
    pub solid_fill: Rgba,
    pub border: Rgba,
}

pub fn choose_look(preference: LookPreference, budget: RenderingBudget, pixel_area: f32) -> Look {
    if budget.reduce_transparency || budget.high_contrast {
        return Look::Solid;
    }
    match preference {
        LookPreference::Solid => Look::Solid,
        LookPreference::Glass => {
            let recipe = GlassRecipe::for_layer(Layer::Floating);
            if recipe.frame_cost_ms(pixel_area, budget) <= budget.frame_budget_ms {
                Look::Glass
            } else {
                Look::Solid
            }
        }
        LookPreference::Automatic => {
            let recipe = GlassRecipe::for_layer(Layer::Floating);
            let budget_limit = budget.frame_budget_ms * 0.5;
            let affordable = recipe.frame_cost_ms(pixel_area, budget) <= budget_limit;
            if affordable {
                Look::Glass
            } else {
                Look::Solid
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SurfaceRequest {
    pub layer: Layer,
    pub dark: bool,
    pub parent: Option<Look>,
    pub preference: LookPreference,
    pub budget: RenderingBudget,
    pub pixel_area: f32,
    pub solid_fill: Rgba,
    pub border: Rgba,
}

pub fn material_for(request: SurfaceRequest) -> Material {
    let layered_on_glass = matches!(
        (request.layer, request.parent),
        (
            Layer::Panel | Layer::Card | Layer::Floating,
            Some(Look::Glass),
        )
    );
    let look = if request.layer != Layer::Backdrop && !layered_on_glass {
        choose_look(request.preference, request.budget, request.pixel_area)
    } else {
        Look::Solid
    };
    Material {
        look,
        glass: if look == Look::Glass {
            Some(GlassRecipe::for_layer_on(request.layer, request.dark))
        } else {
            None
        },
        solid_fill: request.solid_fill,
        border: request.border,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadiusScale {
    pub small: i32,
    pub medium: i32,
    pub large: i32,
    pub xlarge: i32,
    pub panel: i32,
}

impl RadiusScale {
    pub const DEFAULT: Self = Self {
        small: 6,
        medium: 10,
        large: 14,
        xlarge: 20,
        panel: 28,
    };

    pub fn child(radius: i32, padding: i32) -> i32 {
        (radius - padding).max(0)
    }

    pub fn values(self) -> [i32; 5] {
        [self.small, self.medium, self.large, self.xlarge, self.panel]
    }
}

pub const GRID: i32 = 4;
pub const SPACING_STEPS: [i32; 5] = [4, 8, 16, 24, 32];
pub const ROW_HEIGHTS: [i32; 3] = [32, 40, 48];

pub fn snap_to_grid(value: i32) -> i32 {
    (value as f32 / GRID as f32).round() as i32 * GRID
}

pub fn on_grid(value: i32) -> bool {
    value % GRID == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduction_forces_solid() {
        let budget = RenderingBudget {
            reduce_transparency: true,
            ..RenderingBudget::default()
        };
        assert_eq!(
            choose_look(LookPreference::Glass, budget, 10_000.0),
            Look::Solid
        );
    }

    #[test]
    fn high_contrast_forces_solid() {
        let budget = RenderingBudget {
            high_contrast: true,
            ..RenderingBudget::default()
        };
        assert_eq!(
            choose_look(LookPreference::Automatic, budget, 10_000.0),
            Look::Solid
        );
    }

    #[test]
    fn automatic_gives_glass_when_it_is_cheap() {
        assert_eq!(
            choose_look(
                LookPreference::Automatic,
                RenderingBudget::default(),
                200_000.0
            ),
            Look::Glass
        );
    }

    #[test]
    fn automatic_gives_solid_when_the_blur_is_too_expensive() {
        let budget = RenderingBudget {
            blur_cost_ratio: 40.0,
            ..RenderingBudget::default()
        };
        assert_eq!(
            choose_look(LookPreference::Automatic, budget, 1_296_000.0),
            Look::Solid
        );
    }

    #[test]
    fn glass_never_sits_on_glass() {
        let material = material_for(SurfaceRequest {
            dark: true,
            layer: Layer::Card,
            parent: Some(Look::Glass),
            preference: LookPreference::Glass,
            budget: RenderingBudget::default(),
            pixel_area: 50_000.0,
            solid_fill: Rgba::rgb(20, 22, 28),
            border: Rgba::rgb(40, 44, 52),
        });
        assert_eq!(material.look, Look::Solid);
        assert!(material.glass.is_none());
    }

    #[test]
    fn backdrop_is_never_glass() {
        let material = material_for(SurfaceRequest {
            dark: true,
            layer: Layer::Backdrop,
            parent: None,
            preference: LookPreference::Glass,
            budget: RenderingBudget::default(),
            pixel_area: 10_000.0,
            solid_fill: Rgba::rgb(8, 9, 12),
            border: Rgba::rgb(30, 32, 38),
        });
        assert_eq!(material.look, Look::Solid);
    }

    #[test]
    fn a_card_directly_on_the_window_can_be_glass() {
        let material = material_for(SurfaceRequest {
            dark: true,
            layer: Layer::Card,
            parent: None,
            preference: LookPreference::Glass,
            budget: RenderingBudget::default(),
            pixel_area: 50_000.0,
            solid_fill: Rgba::rgb(20, 22, 28),
            border: Rgba::rgb(40, 44, 52),
        });
        assert_eq!(material.look, Look::Glass);
        assert!(material.glass.is_some());
    }

    #[test]
    fn bigger_floating_surfaces_blur_more() {
        let small = GlassRecipe::for_layer(Layer::Backdrop);
        let big = GlassRecipe::for_layer(Layer::Floating);
        assert!(big.blur_radius > small.blur_radius);
        assert!(big.shadow_blur > small.shadow_blur);
        assert!(big.edge_highlight > small.edge_highlight);
    }

    #[test]
    fn downsampled_blur_costs_less_than_full_resolution() {
        let recipe = GlassRecipe::for_layer(Layer::Floating);
        let budget = RenderingBudget::default();
        let cost = recipe.frame_cost_ms(400_000.0, budget);
        let naive = 400_000.0 * 2.0 * 0.35 / 1_000_000.0;
        assert!(cost < naive);
    }

    #[test]
    fn child_radius_subtracts_padding() {
        assert_eq!(RadiusScale::child(20, 8), 12);
        assert_eq!(RadiusScale::child(10, 16), 0);
    }

    #[test]
    fn scale_holds_the_five_agreed_radii() {
        assert_eq!(RadiusScale::DEFAULT.values(), [6, 10, 14, 20, 28]);
    }

    #[test]
    fn spacing_and_rows_sit_on_the_grid() {
        assert!(SPACING_STEPS.iter().all(|value| on_grid(*value)));
        assert!(ROW_HEIGHTS.iter().all(|value| on_grid(*value)));
        assert_eq!(snap_to_grid(11), 12);
        assert_eq!(snap_to_grid(10), 12);
        assert!(on_grid(SPACING_STEPS[4] + ROW_HEIGHTS[1]));
    }
}
