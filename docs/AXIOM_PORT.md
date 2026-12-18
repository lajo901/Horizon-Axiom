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

1. Complete shared foundations: build the reusable Brush Engine and Selection operations on the existing editor routing and bounded history.
2. Finish Elevation with continuous strokes, smoothing, configurable falloff, accurate preview, cancellation, and undo/redo.
3. Extend Painter and complete clipboard with full block-state copy/cut/paste, transforms, and filters.
4. Add volumetric selection tools and construction tools: box/freehand/lasso/magic selection, shape generation, extrude, stamp, text, shatter and weld.
5. Implement path, ruler, annotations, builder tools, symmetry, and the remaining terrain tools.
6. Implement menu operations, world properties, blueprints and schematic workflows, custom blocks, display entities and editing capabilities.
7. Match the full Axiom panel layout, icons, dropdowns, keyboard shortcuts and persistent settings as the feature groups become functional.

Keep the tool catalog and this table current as each feature moves from planned to partial or complete. Record source-confirmed behavior, actual game observations, and unknowns separately in [BEHAVIOR_RESEARCH.md](BEHAVIOR_RESEARCH.md). Avoid claiming whole-system support when only a basic mode is available.
