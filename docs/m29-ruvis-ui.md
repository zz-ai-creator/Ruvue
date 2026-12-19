# Ruvis UI declaration index d0f28da5bc7b10fe8174342415968c5700be4d2b

Source inventory including conditional declarations. Names alone do not prove availability.

## ui.rs

Change, Draw, Error, Handle, Image, Ink, Scene, Stats, Visual, accent, append, apply, bounds, child_order, display_list, layout_bounds, lifecycle_counts, logical_size, measurements, new, physical_size, pixel_bytes, pixels, png, prefers_reduced_motion, properties, remove, render, reorder_children, resize, resolved_height, resolved_width, root, sampled_height, sampled_width, sampled_width_percent, save, set_collection_pruning, set_paint_only_updates, set_render_timing, svg

## ui/backend.rs

bytes, layer, recycle, render_cache_bytes, set_render_cache_budget, snapshot

## ui/canvas/brush.rs

Brush, Gradient, Repeat, add_stop, conic, draw_image, draw_image_at, linear, radial

## ui/canvas/filters.rs

brightness, contrast, grayscale, hue_rotate, invert, opacity, saturate, sepia

## ui/canvas/lettering.rs

Baseline, Font, Metrics, fill_text, measure_text, register_font, stroke_text

## ui/canvas/paths.rs

arc, arc_to, begin_path, bezier_curve_to, clear_rect, clip, clip_path, close_path, current_path, ellipse, fill, fill_path, fill_rect, is_point_in_path, is_point_in_stroke, line_to, move_to, quadratic_curve_to, rect, round_rect, stroke, stroke_path, stroke_rect

## ui/canvas/recording.rs

CanvasSubmission, recording, sync

## ui/canvas.rs

Canvas2D, State, finish, get_image_data, new, put_image_data, reset, reset_transform, restore, rotate, save, scale, set_line_dash, size, snapshot, transform, translate

## ui/clock.rs

ClockId, animate, deadline, loop_opacity, loop_translate_x, set_clock_time, set_translate_x_fraction, stop, tick, timer

## ui/composition.rs

Affine, BackgroundGradient, Easing, LinearGradient, Transition, local_point, sample, set_background_gradient, set_clip_children, set_gradient, set_opacity, set_transform, transition, transition_eased, transition_height, transition_width, transition_width_percent

## ui/contract.rs

CAPABILITIES, CONTRACT_VERSION, Event, Record, Snapshot, View, drain_records, records, snapshot, trace

## ui/devices.rs

Clipboard, Contact, Cursor, DragOffer, DropPhase, KeyMatch, MemoryClipboard, PointerDevice, PointerPhase, Shortcut, Transfer, announce, announcement, auto_scroll, cancel_drag, clear_shortcuts, contact, cursor, data, dispatch_contact, drag_leave, drag_offer, drag_over, drop_offer, format, new, on_contact, on_drop, on_shortcut, preview, set_cursor, set_drag_source, validate

## ui/drawing/spatial.rs

distance, expand, hit, insert, intersecting, mapped, query_bounds, region, remove

## ui/drawing.rs

Camera, Drawing, DrawingFrame, Export, Graphic, PathFrame, detach, export, get, into_image, local_point, local_to_world, matrix, new, pan, pixels, png, project, remove, replace_part, set, set_matrix, size, sync, sync_paths, sync_viewport, unproject, viewport_point, world_to_local, zoom, zoom_at

## ui/edit.rs

Edit, Editor, apply, caret_area, clipboard_text, composing, display, display_text, edit, editor, is_multiline, is_password, is_read_only, multiline, new, place_caret, place_caret_at, placeholder, position, reconcile_editor, selected, selection_offsets, set_editor_color, set_editor_controlled, set_editor_font, set_editor_layout_padding, set_editor_placeholder, set_editor_read_only, set_editor_selection, set_editor_subpixel, set_password, text, text_area, text_field

## ui/forms.rs

progress, set_button_theme, set_native_appearance, set_progress, set_select_indicator

## ui/gpu.rs

AngleRenderer, WebGlRenderer, detach, new, prefer_angle, render, render_angle, set_angle_adapter, set_angle_readback

## ui/grid.rs

GridAxis, GridCell, GridRange, GridStyle, VirtualGrid, accessible_grid_cell, contains, count, freeze_grid, grid, grid_cell, grid_cells, grid_hit, grid_selection, index, new, offset, resize, resize_grid_track, reveal_grid_cell, select_grid, size, update_grid, virtual_grid

## ui/input.rs

AriaCurrent, Input, InputModality, Role, SpinValue, accessibility_hidden, accessible_description, accessible_value, aria_current, aria_modal, aria_pressed, button_key, captured, control, control_state, controls, dispatch, dispatch_at, expanded, focus_first_descendant, focus_preserving_modality, focused, has_popup, hit_test, hovered, hovered_node, is_invalid, last_input_modality, orientation_vertical, pointer_leave, pointer_move, pressed_node, required, semantic_parent, semantics, set_accessibility_hidden, set_accessible_description, set_accessible_value, set_aria_current, set_aria_modal, set_aria_pressed, set_controls, set_expanded, set_focus_ring, set_focusable_disabled, set_has_popup, set_image_alt, set_invalid, set_label_target, set_modal_backdrop, set_orientation_vertical, set_pointer_click, set_required, set_spin_value, set_tab_stop, spin_value

## ui/lcd.rs

build, bytes, coverage, glyph, len, paint, paint_field, paint_over_field, rgb, shape

## ui/paint.rs

TextMetrics, text_cache_entries, text_metrics

## ui/popup.rs

HintOptions, OverlayOptions, OverlayPlacement, active_hint, active_popup, anchored_hint, anchored_overlay, anchored_overlay_with, anchored_popup, dismiss, dismiss_chain, dismiss_hint, modal_layer, on_hint_closed, overlay, popup, popup_parent, set_anchored_height, set_overlay_placement

## ui/primitives/effects.rs

Effect

## ui/primitives.rs

paint, visual

## ui/resize.rs

ResizeMode, resized_size, set_resize

## ui/resources.rs

Canvas, ImageCache, ImageFit, bytes, decode, decode_async, fill, finish, intrinsic_size, load, new, set_clip_radius, set_clip_radius_ratio, set_image_background, set_image_fit, set_image_position, stroke

## ui/route.rs

Gesture, KeyInput, gesture, on_gesture, on_key, route_key, route_physical_key

## ui/rows.rs

keyed_list, keyed_row, update_keyed

## ui/runs.rs

TextRun, set_text_runs

## ui/scroll.rs

ScrollKey, horizontal_range, reveal, scroll_area, scroll_axes, scroll_key, scroll_range, scroll_to, scroll_xy, scrollbars, set_scroll_axes, set_scroll_y, update_rows, virtual_list, virtual_rows, wheel, wheel_pixels, wheel_xy

## ui/selection.rs

clear_text_selection, select_text, selected_text, selecting_text, set_selectable

## ui/style.rs

Appearance, ControlState, Decoration, RadialMask, Shadow, TextAlign, TextStyle, appearance, set_appearance, set_border_colors, set_box_shadows, set_decoration, set_disabled, set_inset_outline, set_inset_shadow, set_inset_shadows, set_outer_outline, set_overflow_visible, set_radial_mask, set_text_style, set_z_index

## ui/surface.rs

Surface, SurfaceBitmap, SurfaceDiagnostics, SurfaceLayout, SurfaceMapping, SurfaceTarget, from_rgba8, host_to_source, hwnd, is_alive, layout, local_clip, new, parent_hwnd, pixels, rgba8, set_surface, set_surface_bitmap, set_surface_intrinsic, size, source_to_host, surface_diagnostics, surface_layout

## ui/text.rs

a, b, bounds, font, g, get_image, layout_runs, monochrome, new, physical, r, register_web_font, rgb, rgba, shape, shape_runs, static_face, with_pixels

## ui/texture_surface.rs

TextureContext, TextureSurface, accept, device, generation, new, poll, register, set_surface_texture, supersede, visible

## ui/vector.rs

Vector, contains, ellipse, line, path, polyline
