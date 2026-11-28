//! From-scratch LogForge-SIEM design system (`src/ui`).
//!
//! Provides WCAG 2.2 AA colour tokens, 4 px spacing grid, tabular-numeral bitmap typography,
//! cubic-bezier motion curves with reduced-motion support, collapsible navigation rail state
//! with staggered label entry and smooth sliding active tile, custom charts, tables, controls,
//! and a software RGBA/0RGB pixel canvas independent of any stock widget toolkit.

pub mod canvas;
pub mod charts;
pub mod motion;
pub mod nav_rail;
pub mod theme;
pub mod widgets;

pub use canvas::{Canvas, Rect};
pub use charts::{render_bar_chart, render_line_chart, render_ring_chart, ChartSeries};
pub use motion::{ease_in_cubic, ease_out_cubic, Tween};
pub use nav_rail::{NavItem, NavRailState, NavSection, NAV_ITEMS};
pub use theme::{
    contrast_ratio, CategoricalPalette, Rgba, SeverityPalette, ThemeTokens,
};
pub use widgets::*;
