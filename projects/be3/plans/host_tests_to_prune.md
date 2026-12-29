# Host tests to merge, make thorough or drop

Depends on: none.

A list for the user to choose from; nothing here is decided or done. Made in December 2026 by reading
most of the 449 tests of projects/be3/crates/be-host-tests, with nothing run. It fills in two of the
options in projects/monorepo/plans/deferred/faster_verify.md, step 6: scenarios and a core set.

**The savings are estimates**, in CPU s of a verify that reruns every host test, from what
projects/be3/guides/performance.md measured: a test about 4.7 on average, a start about 4 alone and 1
as a later one of its group. So a dropped small test saves 2 to 3 and a merged one about 2 (its start
and its repeated opening steps). Verify's wall time is about execution s / 16.

**What it comes to:** A to C save about 150 of some 2,000 CPU s (449 tests at 4.7), so about 10 s of
wall time. Only a core set (D) saves more.

## A. Make thorough

| Saves | Test | Why | No longer caught before landing |
| --- | --- | --- | --- |
| 25 | `a_large_file_picked_into_a_canvas_streams_in_steps_no_longer_than_a_small_ones` | Lands the same 4 and 32 MiB files with the same code as its twin `a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones`, which is thorough for its 25 CPU s. `adds_an_image_a_canvas_picks_through_the_root` still picks a small file. | A picked file read whole rather than in chunks |
| 10 | `on_e_paper_making_a_chat_is_drawn_once_whichever_app_hears_of_it_last` | Three hosts, one a seed; the other tests over several seeds are thorough. `on_e_paper_what_a_person_does_in_a_chat_and_the_files_is_drawn_once` stays. | A flash that only one of these orders shows |
| 7 | `on_a_phone_a_pages_bars_float_over_it_in_every_theme` | Six paintings, through Settings for each theme. `on_a_phone_pages_run_on_beneath_the_bar` and `on_a_phone_a_page_runs_on_to_the_screens_edges` paint the same bars in the default theme. | A bar wrong only in Light, OLED dark or E-paper |

## B. Drop: another test shows the same (about 28 together)

"Same painting" means the two accepted `.paint` files are byte for byte the same.

| Test | Shown by | No longer caught |
| --- | --- | --- |
| `shows_a_joined_dock` | `a_beui_demos_dock_joins_the_workspace_dock_as_a_locked_group`: the same steps, same painting | Nothing |
| `picks_from_a_joined_canvas_tab_menu` | `the_canvas_menu_ticks_its_grid_and_profile_in_submenus`: picks the same row and waits for the same tick, same painting | Nothing |
| `the_desktop_shell_opens_and_closes_cleanly`, `shows_the_desktop_shell` | `holds_the_desktops_bars_and_opens_their_grips_menus`: the same start, same painting, then goes on | Nothing |
| `the_host_opens_its_files_and_closes_cleanly` | `shows_its_signed_in_block_stack`: the same start, same painting | Nothing |
| `a_device_restarted_offline_still_lists_a_block_it_made` (two devices, saves more) | `a_device_restarted_offline_still_lists_a_block_it_made_offline`: begins with all of its steps | Nothing; move its comment there |
| `a_text_just_typed_in_is_kept_as_the_system_stops_the_host` | `the_system_stops_a_host_only_once_its_apps_took_in_their_input`: the same with the app held | A stop that loses keys only when the app answers at once |
| `closing_a_tab_shuts_its_editor_down` | `an_app_with_no_editor_open_stops_once_idle_for_a_while`: closes the same tab, then watches its app stop | Nothing |
| `on_a_phone_a_canvas_draws_beneath_the_bar` | `on_a_phone_a_page_runs_on_to_the_screens_edges`: asserts the same size for the canvas and paints it | Nothing |
| `my_files_offers_no_delete` | be-app-file-tree's `my_files_offers_no_delete_but_another_workspace_does` | The host giving My files another id than the app expects |
| `a_presentation_menu_offers_new_slides_first` | be-app-workspace's `a_presentation_offers_its_slide_templates_first`; every presentation test picks a page in that menu | The painting of the menu with the real templates |
| `a_dock_grip_menu_row_loses_its_highlight_when_the_pointer_leaves_the_menu` | beui-host's `a_context_menu_row_loses_its_highlight_when_the_pointer_leaves_it`; `the_files_new_menu_row_loses_its_highlight_when_the_pointer_leaves` keeps the case between two apps | The case of a menu the root itself draws |

## C. Merge into a scenario

A merged test asserts all it did, so nothing goes uncaught. The price: a failure hides what comes after
it in the scenario, names it less exactly, and a rerun repeats more. Paintings stay.

| Saves | Tests | Into |
| --- | --- | --- |
| 15 | `a_device_restarted_offline_catches_up_once_it_reconnects`, `a_device_restarted_offline_still_lists_a_block_another_device_made`, `a_device_restarted_offline_reopens_the_document_it_had_open` | One of two devices: five starts become two, one restart offline serves all three |
| 14 | `the_add_menu_opens_at_the_files_button_that_asked`, `the_add_menu_reaches_past_narrow_files_and_closes_on_a_press_outside`, `the_add_menu_fits_a_short_window_and_scrolls_inside_itself`, `the_add_menu_takes_the_pointer_over_the_splitter_beneath_it`, `going_back_from_the_add_pickers_location_page_grows_the_menu_again`, `going_back_from_the_add_pickers_location_page_draws_the_menu_and_its_card_in_the_same_frame`, `clicking_away_from_the_add_picker_my_files_opened_closes_it`, `a_second_click_on_a_zoomed_workspaces_add_button_closes_its_menu` | One of the menu where it opens (first four), one of its pages (next two), one zoomed into My files (last two) |
| 12 | `lists_an_organizations_members_and_their_roles`, `shows_the_link_to_send_the_invited_person`, `warns_of_a_member_no_invitation_signed_in`; `asks_before_connecting_two_accounts_by_a_contact_link` | The first three into one; the last into `puts_a_contact_offer_aside_and_removes_a_contact`, which makes the same two accounts contacts |
| 10 | `clicking_another_texts_tab_hands_it_the_caret`, `ctrl_tab_between_two_texts_hands_the_caret_to_the_text_shown`, `hands_a_tab_clicked_the_keyboard`, `a_click_into_the_second_of_two_empty_texts_types_there`, `leaves_the_workspace_tabs_alone_while_its_palette_is_open` | One that makes the texts One and Two once; the empty texts first |
| 10 | `a_joined_demos_tab_bodies_are_in_the_accessibility_tree`, `a_joined_blocks_tabs_carry_its_menu`, `opens_its_palette_from_a_frame_menu`, `opens_a_joined_blocks_details_from_its_tab`, `closing_a_demos_block_tab_closes_the_tabs_its_dock_put_in_the_workspace` | `a_beui_demos_dock_joins_the_workspace_dock_as_a_locked_group`, the close last |
| 8 | `presenting_a_deck_again_and_again_adds_no_blocks`, `be_root_shows_a_presenting_editors_tooltip`, `a_presented_slide_takes_clicks_and_leaves_the_keys_to_the_deck` | `presenting_a_deck_fills_the_screen_until_escape`: all make a deck and present it |
| 5 | `a_program_hears_that_the_desktop_took_a_chord_from_it`, `a_program_that_keeps_the_pointer_within_it_loses_it_to_super_escape` | `a_program_locks_the_pointer_until_super_escape_takes_it_back`: one test window each, pressed first |
| 5 | `super_opens_the_apps_panel_with_nothing_focused`, `a_control_focused_in_the_desktops_apps_panel_reads_as_focused` | `typing_after_a_new_session_opens_reaches_the_session`: open the panel by key, then use it |
| 2 each | `an_idle_app_stops_at_once_while_memory_is_short` into `an_app_with_no_editor_open_stops_once_idle_for_a_while`; `the_rename_card_takes_the_keyboard_with_its_name_selected` into `the_rename_card_from_the_files_reaches_past_them`; `the_canvas_dock_opens_the_add_menu_at_its_block_button` into `shows_a_picker_a_canvas_places`; `shows_a_checklist_in_place_on_a_canvas` into `a_checklist_on_a_canvas_works_in_place_and_zooms_with_it` | The same opening steps in each pair |

## D. A core set in verify, the rest thorough

Whole areas that few changes touch could leave verify; CI has no schedule for thorough tests
(.github/workflows/thorough.yml is started by hand), so they would need one, or their area's author to
run them. At 4.7 CPU s a test, or more, as these draw on a GPU or restart:

| Saves | Area | Goes unseen until a thorough run |
| --- | --- | --- |
| 125 | The 27 tests with `reports: true` (recordings, reports, the strip) | A recording that no longer replays. Keep the `no_file_of_a_…` tests: a leaked secret can't be taken back |
| 85 | The 18 tests that open a program's window on the desktop | A chord, popup or title bar gone wrong between the root and a Wayland program |
| 80 | The 17 tests of a root in space or of the testing roots | A root's failure shown wrongly, a panel in space. Keep the ones that lock the session |

Not proposed: the tests of a text kept as the window closes, a phone ends the app or a paste has yet to
land. They look alike, but each ends the app another way, and what they catch is lost text.

Reruns, not a full verify's cost: 78 tests in verify are not named in `APPS`
(projects/be3/crates/be-host-tests/BUCK), so they stage every app and rerun when any app changes, though
nearly all open only one to three apps, mostly Text or Canvas. Naming these is free.
