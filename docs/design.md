# Sylumo Design - Utilitarian Minimalism

## Manifesto

1. **Function over ornament.** Every pixel must earn its place.
2. **One grid, one radius, one border width.** Spacing: 2/4/8/12/16/24/32. Radius: **2px** on `util_light`, **6px** on the default `util_dark`. Border: **1px**. Focus ring: **2px** outset.
3. **Color means meaning.** Accent = action. On the default dark theme the accent is a light blue. Danger = destructive. Muted = secondary. No decorative gradients, glow, or glass.
4. **States without animation.** default / hover / active / focus / disabled / error must be distinguishable statically.
5. **Density.** `compact`, `comfortable`, and `touch` - same components, different spacing/control heights. Touch controls are at least 44px tall. Phone factories: `Theme::touch()`, `util_light_touch()`, `util_dark_touch()`.
6. **Plain chrome.** Cards are background + border + padding. No shadow stacks. Elevation is at most a solid 1px offset.

## Forbidden

- Glow / blur shadows / neon
- `rounded-full` pills as default controls
- Multi-stop decorative gradients
- Bounce / overshoot motion in chrome
- Marketing-landing aesthetics inside the toolkit

## Allowed

- 1px hairlines
- Solid fills
- Optional single solid-offset elevation (no blur)
- Monochrome stroke icons (1.5px), sizes 16/20/24
- Motion: 0ms default; 100-160ms ease-out only for overlay open/close; honor reduce-motion

## Control sizes

| Size | Height | Touch density |
| ---- | ------ | ------------- |
| sm   | 24     | 44            |
| md   | 32     | 44            |
| lg   | 40     | 44            |

`AppBar` uses at least 56 on touch density. `BottomNav` is always at least 56.

## Type scale

| Token   | Size | Line-height |
| ------- | ---- | ----------- |
| caption | 11   | 14          |
| body    | 13   | 18          |
| label   | 13   | 16          |
| title   | 16   | 22          |
| display | 22   | 28          |

## Density

|               | compact | comfortable | touch |
| ------------- | ------- | ----------- | ----- |
| space unit    | 4       | 8           | 12    |
| control pad x | 8       | 12          | 12    |

## Contrast

Body text on background and elevated surfaces must meet **WCAG AA** (≥ 4.5:1) for normal text. Unit tests enforce util themes.
