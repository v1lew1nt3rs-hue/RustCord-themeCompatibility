# Crimson Native Theme + Vencord Compatibility

This document tracks the native RustCord implementation. It deliberately separates features that already exist from work that still needs implementation. The in-app theme is named Crimson to avoid reusing the upstream Chillax branding.

## Existing foundations

- CSS theme translation: `crates/rencord/src/theme.rs` maps supported Discord CSS colour variables and font names into RustCord's native palette. It does not execute arbitrary CSS.
- Native appearance: `apps/rustcord/src/style.rs` owns the egui palette and font setup.
- Windows backdrop: `apps/rustcord/src/backdrop.rs` already enables the Windows 11 system backdrop / Acrylic path.
- Whole-UI themes: `apps/rustcord/src/ui/ui_theme.rs` provides Classic, macOS, and the new Crimson option (stored as `crimson`, with migration from the earlier `chillax` draft key). Crimson uses the native rounded-control pass; macOS alone enables the system see-through backdrop.
- Plugin framework: `crates/rencord/src/plugins` registers native plugin implementations.

## Crimson Native milestones

### Current branch status
- [x] Added a persisted `crimson` UI-theme key; the earlier draft's `chillax` key and wallpaper preference fields remain readable during migration.
- [x] Added the `#fb5454` accent override and charcoal native palette.
- [x] Crimson reuses the existing rounded-control pass without enabling macOS glass or Dock behavior.
- [x] Poppins is preferred when installed; RustCord falls back to its bundled/system font otherwise.
- [x] Added tests for theme and wallpaper persistence, picker availability, control rounding, wallpaper decoding/cache clearing, image size limits, and the native Vencord plugin registry.
- [x] Added a dedicated native Crimson picker preview, drawn with egui instead of reusing the Classic screenshot.
- [x] Added a native gradient fallback plus local wallpaper selection, persistence, aspect-ratio-preserving rendering, and a background dim slider.
- [x] Wallpaper files are size-bounded before decoding and downscaled to at most 3840 × 2160 before GPU upload.
- [ ] No successful local compile or Windows runtime test has been recorded yet.

### 1. Upstream Chillax compatibility profile

The current compatibility mapping was checked against upstream Chillax 2.1.3:
- Source: [warrayquipsome/Chillax](https://github.com/warrayquipsome/Chillax), `chillax.theme.css` and imported `chillax.css`.
- Exact shared tokens carried into RustCord: `--accentcolorV2`, `--font-name`, `--header-primary`, `--header-secondary`, `--text-normal`, `--text-muted`, `--channels-default`, `--interactive-normal`, `--interactive-hover`, `--interactive-active`, `--interactive-muted`, and `--background-message-hover`.
- Native surface approximations: `--window-colour`, `--sidebar-colour`, and the light/dark settings-modal colours. RustCord uses its own surface renderer, not the upstream CSS blur/filter implementation.
- The upstream repository has no GitHub-detected license file, and its stylesheet explicitly restricts reuse of the Chillax name and branding. The native theme is therefore presented in RustCord as **Crimson**; Chillax is referenced only as the upstream compatibility source. This branch does not bundle upstream CSS, images, or fonts.
- Crimson red accent (from upstream Chillax): `#fb5454` (RGB 251, 84, 84).
- Maps the upstream dark and light text/interactive tokens, #fb5454 accent, #242424 dark sidebar, #d1d1d1 light sidebar, modal surfaces, and message-hover tint into RustCord's palette. Layout-specific CSS selectors and blur filters are not executable in this native UI.
- Crimson has an original red-charcoal gradient backdrop by default; optional local wallpaper selection and dimming are also implemented. Images are limited to 20 MB and 16 megapixels, then downscaled to at most 3840 × 2160 before GPU upload. The image is centre-cropped to fill the window. If the saved image disappears or changes, its cached texture is invalidated. The source stylesheet's default remote wallpaper is not bundled.
- Poppins font when installed, with a sensible fallback (the upstream `--font-name` token).
- Persist settings in RustCord preferences.
- Keep Classic and macOS themes unchanged.

### 2. Background and glass
- Crimson always paints a backdrop inside the client window: the built-in native gradient or the user's local image. Its translucent panels never request the Windows system backdrop.
- The dim slider controls a black overlay on either backdrop, independently from the panels' fixed transparency.
- If a saved image is missing or unsupported, Crimson falls back to its native gradient and clears the stale GPU texture.
- The macOS UI theme continues to use the existing Windows backdrop path on supported Windows systems; the two approaches are not stacked.

### 3. Native UI details
- Rounded Crimson controls and spacing inspired by the upstream stylesheet.
- Optional icon treatment only where RustCord has a stable icon abstraction.
- Folder/member-list changes must be implemented in their native widgets, not by injecting CSS.

## Vencord plugin compatibility

RustCord's base already contains several native Vencord-inspired implementations. This branch adds regression tests for unique plugin IDs and confirms common ports remain registered; it does not duplicate those existing implementations:

| Plugin | Native implementation |
| --- | --- |
| AlwaysTrust | `always_trust.rs` |
| AnonymiseFileNames | `anonymise_file_names.rs` |
| BetterFolders | `better_folders.rs` |
| BetterNsfwTag | `better_nsfw_tag.rs` |
| ClearURLs | `clear_urls.rs` |
| GameActivityToggle | `game_activity_toggle.rs` |
| MemberCount | `member_count.rs` |
| MessageLogger | `message_logger.rs` |
| MessageSelect | `message_select.rs` |
| NoBlockedMessages | `no_blocked_messages.rs` |
| NoPendingCount | `no_pending_count.rs` |
| NoReplyMention | `no_reply_mention.rs` |
| PlatformIndicators | `platform_indicators.rs` |
| ReverseImageSearch | `reverse_image_search.rs` |
| SendTimestamps | `send_timestamps.rs` |
| SilentMessageToggle | `silent_message_toggle.rs` |
| SilentTyping | `silent_typing.rs` |
| TextReplace | `text_replace.rs` |
| Translate | `translate.rs` |
| Unindent | `unindent.rs` |
| ReadAllNotificationsButton, ShowMeYourName, TypingIndicator, CallTimer | `ui_plugins.rs` |
| Dock | `ui_plugins.rs` (RustCord-native; not a Vencord port) |

Privacy-sensitive behaviour stays opt-in: MessageLogger (deleted-message and edit-history retention) and AlwaysTrust (skips external-link warnings) both default to off. A registry test protects the MessageLogger opt-in default.

### Plugin porting rules

1. Prefer small, useful, well-scoped plugins with a clear native equivalent.
2. Check whether the plugin already exists before adding a duplicate.
3. Keep plugins opt-in unless their behavior is harmless and clearly expected.
4. Do not port plugins that collect credentials, bypass account protections, automate spam, or perform stealthy activity.
5. Preserve upstream attribution and license requirements.
6. Add tests for pure logic and document any feature that requires client UI integration.

## Next engineering steps

1. Compare native surface opacity, spacing, and control shape against the upstream stylesheet in a running Windows client.
2. Run formatting, unit tests, and a Windows build before calling the milestone complete.

This is a tracking document, not a claim that the listed milestones are already implemented.
