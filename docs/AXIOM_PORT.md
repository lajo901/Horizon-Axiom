# Axiom to Horizon port scope

The installed Axiom 5.5.0 mod is the behavioral and feature reference. Its JAR declares all rights reserved, so this public repository reimplements behavior in Rust and does not redistribute Axiom Java code or art assets.

## Editor tools

The Axiom UI lists 34 tools. Selection supports two-corner bounds and Fill Selection with the main-hand block, including bounded undo/redo. Elevation supports Raise, Lower, Flatten, Flatten Up, and Flatten Down, one surface layer per click, and bounded undo/redo. Painter supports a basic loaded-surface click with the main-hand block and bounded undo/redo. These are partial implementations, not complete Axiom tools. Fill is an Operations menu command in Axiom, not one of its 34 toolbar tools.

| Group | Tools | Current state |
| --- | --- | --- |
| Selection | Selection, Box Select, Freehand Select, Lasso Select, Magic Select | Two-corner block bounds and outline; Fill Selection plus bounded undo/redo are implemented, other selection variants planned |
| Terrain shaping | Elevation, Flatten, Melt, Smooth, Rock, Roughen, Blend, Sculpt Draw, Slope, Distort, Floodfill | Elevation's five height modes change one surface block per click with undo/redo; continuous strokes and other tools planned |
| Painting | Painter, Biome Painter, Gradient Painter, Noise Painter, Clentaminator, Fluid Ball, Script Brush, Freehand Draw | Painter edits the loaded top surface with the main-hand block and a circular preview; other tools planned |
| Path and measurement | Path, Ruler, Annotation | Planned |
| Construction | Shape, Modelling, Extrude, Stamp, Text, Shatter, Weld | Planned |

## Shared operation path

Fill Selection, Painter, and Elevation create plans of unique coordinates and replacement states. Validation checks world/build-height bounds, reads loaded blocks, captures original states, and removes no-op changes. Horizon `edit_blocks` applies complete typed states through a bulk edit. A mismatched changed count triggers readback and a best-effort rollback of positions that still match the operation's replacement state; only confirmed residual changes are retained in history. The SDK does not promise atomic writes, so rollback reports any remaining or unreadable changes.

## Cursor targeting

The editor's free GUI pointer is converted to a normalized world ray from GUI pixels, viewport size, and the current camera yaw/pitch/FOV. The same loaded-level outline clip target drives Painter/Elevation previews, Target Info, and click actions. This fixes the previous use of the camera-center `view_hit()` for pointer interactions. Runtime behavior still needs user verification; the SDK clip cannot load distant chunks and may return no hit for unloaded or invalid rays.

## Shared brush and selection foundations

`BrushConfig` is a game-independent world-space sampler with sphere, cube, and cylinder shapes; independent radii; Euler orientation; 2D/3D modes; fractional centers; inner radius; falloff and strength. Block positions are sampled at their centers (`integer + 0.5`). Constant falloff is full only in the inner region and zero across the outer transition; Linear and Smooth fade from inner radius to the outer boundary. Enumeration uses deterministic x/y/z order and a sample cap. `BrushStroke` interpolates pointer samples with spacing no greater than half the smallest active radius or 0.25 blocks, whichever is smaller, and merges repeated block influence by maximum weight.

The existing `Selection` remains the two-corner UI cuboid. `SelectionSet` adds a pure union of disjoint cuboids for exact Replace/Add/Subtract/Intersect, checked expand/shrink/offset, and lazy iteration. It caps at 256 regions and 1,048,576 selected blocks. Adjacent cuboids remain separate but iteration is duplicate-free. `ExplicitBlockSet` supports sparse coordinates with deterministic BTree ordering and boolean operations under the same block cap. Neither model is connected to UI controls yet.

## Other Axiom systems

- Selection operations: expand, shrink, smooth, filter, and distort.
- Clipboard: copy, cut, paste, rotation, scaling, keep-existing and paste-air options.
- Undo/redo history and descriptive operation entries. Fill Selection, Painter, and Elevation use the shared operation history with original, expected, and replacement block states.
- Tool masks: block, biome, surface, height, angle, adjacency, selection, visibility and boolean composition.
- Brush shapes, orientation, falloff, radius, strength and continuous strokes.
- Builder tools: clone, erase, move, extrude, mirror, smear and stack, with symmetry controls.
- World operations: fill variants, replace, drain, gravity, waterlog, biome painting, autoshade, analysis and terrain generation. Fill Selection is implemented with session, coordinate and volume validation; remaining operations are planned.
- World properties: time, weather, player state and block simulation rules.
- Blueprints, schematic import/export, custom blocks, annotations and display entities.
- Editor controls, flight and movement capabilities, tool configuration, visual effects and key bindings.

## Port sequence

1. Integrate the Brush Engine into Painter or Elevation while preserving current behavior and grouping each completed stroke into one history operation.
2. Add Selection UI interactions for the new pure selection model without changing the existing two-corner default.
3. Finish Elevation with continuous strokes, smoothing, configurable falloff, accurate preview, cancellation, and undo/redo.
4. Extend Painter and complete clipboard with full block-state copy/cut/paste, transforms, and filters.
5. Add volumetric selection tools and construction tools: box/freehand/lasso/magic selection, shape generation, extrude, stamp, text, shatter and weld.
6. Implement path, ruler, annotations, builder tools, symmetry, and the remaining terrain tools.
7. Implement menu operations, world properties, blueprints and schematic workflows, custom blocks, display entities and editing capabilities.
8. Match the full Axiom panel layout, icons, dropdowns, keyboard shortcuts and persistent settings as the feature groups become functional.

Keep the tool catalog and this table current as each feature moves from planned to partial or complete. Record source-confirmed behavior, actual game observations, and unknowns separately in [BEHAVIOR_RESEARCH.md](BEHAVIOR_RESEARCH.md). Avoid claiming whole-system support when only a basic mode is available.
