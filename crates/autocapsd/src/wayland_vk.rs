use std::ffi::CString;
use std::io::Write;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use tracing::{debug, info, warn};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

const EVDEV_BACKSPACE: u32 = 14;
const EVDEV_RETURN: u32 = 28;
const EVDEV_SPACE: u32 = 57;
const STATIC_GLYPH_BASE_EVDEV: u32 = 200;

const STATIC_GLYPHS: &[(char, &str)] = &[
    ('«', "guillemotleft"),
    ('»', "guillemotright"),
    ('“', "leftdoublequotemark"),
    ('”', "rightdoublequotemark"),
    ('„', "doublelowquotemark"),
    ('‘', "leftsinglequotemark"),
    ('’', "rightsinglequotemark"),
    ('—', "emdash"),
    ('…', "ellipsis"),
];

#[derive(Default)]
struct VkState {
    seat: Option<WlSeat>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for VkState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => {
                    let s = registry.bind::<WlSeat, _, _>(name, version.min(5), qh, ());
                    state.seat = Some(s);
                }
                "zwp_virtual_keyboard_manager_v1" if state.manager.is_none() => {
                    let m = registry.bind::<ZwpVirtualKeyboardManagerV1, _, _>(name, 1, qh, ());
                    state.manager = Some(m);
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for VkState {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for VkState {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for VkState {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

struct ConnectedVk {
    conn: Connection,
    vkbd: ZwpVirtualKeyboardV1,
    has_static_keymap: bool,
    time_counter: u32,
}

pub struct WaylandVirtualKeyboard {
    active: Option<ConnectedVk>,
}

impl WaylandVirtualKeyboard {
    pub fn new() -> Self {
        let mut me = Self { active: None };
        let _ = me.ensure_connected();
        me
    }

    pub fn is_available(&mut self) -> bool {
        self.ensure_connected()
    }

    /// Atomically emits `backspaces` + `text` (and optional space) over `zwp_virtual_keyboard_v1`,
    /// waiting via `roundtrip()` so the compositor processes every event strictly in order.
    pub fn emit_backspaces_and_text(
        &mut self,
        backspaces: usize,
        text: &str,
        tap_space: bool,
    ) -> bool {
        if !self.ensure_connected() {
            return false;
        }
        let Some(ctx) = self.active.as_mut() else {
            return false;
        };

        let mut all_static = true;
        for ch in text.chars() {
            if static_evdev_for_char(ch).is_none() {
                all_static = false;
                break;
            }
        }

        if all_static {
            if !ctx.has_static_keymap {
                let km = build_static_keymap();
                if let Err(e) = upload_keymap(&ctx.vkbd, &ctx.conn, &km) {
                    warn!("Failed to upload static virtual-keyboard keymap: {e}");
                    self.active = None;
                    return false;
                }
                ctx.has_static_keymap = true;
            }

            // Neutralize modifiers on this virtual keyboard
            ctx.vkbd.modifiers(0, 0, 0, 0);

            for _ in 0..backspaces {
                tap_vk_key(&ctx.vkbd, &mut ctx.time_counter, EVDEV_BACKSPACE);
            }
            for ch in text.chars() {
                if let Some(code) = static_evdev_for_char(ch) {
                    tap_vk_key(&ctx.vkbd, &mut ctx.time_counter, code);
                }
            }
            if tap_space {
                tap_vk_key(&ctx.vkbd, &mut ctx.time_counter, EVDEV_SPACE);
            }
        } else {
            let unique_chars: Vec<char> = collect_unique_chars(text);
            let km = build_dynamic_keymap(&unique_chars);
            if let Err(e) = upload_keymap(&ctx.vkbd, &ctx.conn, &km) {
                warn!("Failed to upload dynamic virtual-keyboard keymap: {e}");
                self.active = None;
                return false;
            }
            ctx.has_static_keymap = false;
            ctx.vkbd.modifiers(0, 0, 0, 0);

            for _ in 0..backspaces {
                tap_vk_key(&ctx.vkbd, &mut ctx.time_counter, EVDEV_BACKSPACE);
            }
            for ch in text.chars() {
                if let Some(idx) = unique_chars.iter().position(|&c| c == ch) {
                    tap_vk_key(
                        &ctx.vkbd,
                        &mut ctx.time_counter,
                        STATIC_GLYPH_BASE_EVDEV + idx as u32,
                    );
                }
            }
            if tap_space {
                tap_vk_key(&ctx.vkbd, &mut ctx.time_counter, EVDEV_SPACE);
            }
        }

        if let Err(e) = ctx.conn.roundtrip() {
            warn!("Wayland virtual-keyboard roundtrip failed: {e}");
            self.active = None;
            return false;
        }
        true
    }

    fn ensure_connected(&mut self) -> bool {
        if self.active.is_some() {
            return true;
        }
        let conn = match Connection::connect_to_env() {
            Ok(c) => c,
            Err(e) => {
                debug!("Wayland virtual keyboard unavailable (connect_to_env): {e}");
                return false;
            }
        };

        let display = conn.display();
        let mut event_queue = conn.new_event_queue();
        let qh = event_queue.handle();
        let mut state = VkState::default();
        let _registry = display.get_registry(&qh, ());

        if let Err(e) = event_queue.roundtrip(&mut state) {
            debug!("Wayland virtual keyboard registry roundtrip failed: {e}");
            return false;
        }

        let (Some(seat), Some(manager)) = (state.seat, state.manager) else {
            debug!("Compositor does not expose zwp_virtual_keyboard_manager_v1 / wl_seat");
            return false;
        };

        let vkbd = manager.create_virtual_keyboard(&seat, &qh, ());
        let static_km = build_static_keymap();
        if let Err(e) = upload_keymap(&vkbd, &conn, &static_km) {
            warn!("Failed to initialize static virtual-keyboard keymap: {e}");
            return false;
        }

        info!("Connected Wayland zwp_virtual_keyboard_v1 backend for typographic input");
        self.active = Some(ConnectedVk {
            conn,
            vkbd,
            has_static_keymap: true,
            time_counter: 1,
        });
        true
    }
}

fn static_evdev_for_char(ch: char) -> Option<u32> {
    match ch {
        ' ' => Some(EVDEV_SPACE),
        '\n' => Some(EVDEV_RETURN),
        _ => STATIC_GLYPHS
            .iter()
            .position(|(c, _)| *c == ch)
            .map(|idx| STATIC_GLYPH_BASE_EVDEV + idx as u32),
    }
}

fn tap_vk_key(vkbd: &ZwpVirtualKeyboardV1, counter: &mut u32, evdev_code: u32) {
    *counter = counter.wrapping_add(1);
    vkbd.key(*counter, evdev_code, 1);
    *counter = counter.wrapping_add(1);
    vkbd.key(*counter, evdev_code, 0);
}

fn upload_keymap(
    vkbd: &ZwpVirtualKeyboardV1,
    conn: &Connection,
    keymap_str: &str,
) -> anyhow::Result<()> {
    let bytes = keymap_str.as_bytes();
    let fd = create_memfd_with_bytes(bytes)?;
    // WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1 = 1
    vkbd.keymap(1, fd.as_fd(), bytes.len() as u32);
    conn.roundtrip()?;
    Ok(())
}

fn create_memfd_with_bytes(data: &[u8]) -> anyhow::Result<OwnedFd> {
    let name = CString::new("autocaps-xkb-keymap")?;
    let raw_fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if raw_fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
    let mut file = std::fs::File::from(fd);
    file.write_all(data)?;
    file.flush()?;
    Ok(OwnedFd::from(file))
}

fn collect_unique_chars(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for ch in text.chars() {
        if !out.contains(&ch) {
            out.push(ch);
        }
    }
    out
}

pub fn build_static_keymap() -> String {
    let mut mappings = Vec::with_capacity(STATIC_GLYPHS.len());
    for (idx, (_, sym_name)) in STATIC_GLYPHS.iter().enumerate() {
        mappings.push((STATIC_GLYPH_BASE_EVDEV + idx as u32, (*sym_name).to_string()));
    }
    render_xkb_keymap(&mappings)
}

fn build_dynamic_keymap(chars: &[char]) -> String {
    let mut mappings = Vec::with_capacity(chars.len());
    for (idx, &ch) in chars.iter().enumerate() {
        let sym = format!("U{:04X}", ch as u32);
        mappings.push((STATIC_GLYPH_BASE_EVDEV + idx as u32, sym));
    }
    render_xkb_keymap(&mappings)
}

fn render_xkb_keymap(extra_keys: &[(u32, String)]) -> String {
    let mut keycodes = String::new();
    let mut symbols = String::new();

    for (evdev_code, sym) in extra_keys {
        let xkb_code = evdev_code + 8;
        let kc_name = format!("K{xkb_code}");
        keycodes.push_str(&format!("        <{kc_name}> = {xkb_code};\n"));
        symbols.push_str(&format!(
            "        key <{kc_name}> {{ type = \"ONE_LEVEL\", [ {sym} ] }};\n"
        ));
    }

    format!(
        r#"xkb_keymap {{
    xkb_keycodes "(autocaps-vk)" {{
        minimum = 8;
        maximum = 255;
        <BKSP> = 22;
        <RTRN> = 36;
        <SPCE> = 65;
{keycodes}    }};
    xkb_types "complete" {{
        virtual_modifiers NumLock;
        type "ONE_LEVEL" {{
            modifiers = none;
            level_name[Level1] = "Any";
        }};
    }};
    xkb_compatibility "complete" {{
        interpret Any+AnyOf(all) {{ action = SetMods(modifiers=modMapMods); }};
    }};
    xkb_symbols "autocaps" {{
        key <BKSP> {{ type = "ONE_LEVEL", [ BackSpace ] }};
        key <RTRN> {{ type = "ONE_LEVEL", [ Return ] }};
        key <SPCE> {{ type = "ONE_LEVEL", [ space ] }};
{symbols}    }};
}};
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use xkbcommon::xkb;

    #[test]
    fn static_vk_keymap_compiles_and_maps_all_typographic_glyphs() {
        let km_str = build_static_keymap();
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_string(
            &ctx,
            km_str,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::COMPILE_NO_FLAGS,
        )
        .expect("static VK XKB keymap must compile");

        for (idx, (expected_char, _)) in STATIC_GLYPHS.iter().enumerate() {
            let xkb_code: xkb::Keycode = (STATIC_GLYPH_BASE_EVDEV + idx as u32 + 8).into();
            let syms = keymap.key_get_syms_by_level(xkb_code, 0, 0);
            assert_eq!(syms.len(), 1);
            let cp = xkb::keysym_to_utf32(syms[0]);
            assert_eq!(char::from_u32(cp), Some(*expected_char));
        }

        let bksp_syms = keymap.key_get_syms_by_level(22u32.into(), 0, 0);
        assert_eq!(bksp_syms, &[xkb::Keysym::BackSpace]);
    }
}
